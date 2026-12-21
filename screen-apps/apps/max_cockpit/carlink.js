'use strict';
/*
 * Car link of MAX Cockpit (our own code; Node 8 on the head unit). The head unit's own diagnostic service (TASU) carries
 * UDS requests to the car's control units; this file is the app's only way to them.
 *
 *   var link = carlink.open(log);            // never throws; link.ready is a promise that resolves once it is set up
 *   link.physical(0x40, 0x22, [0xDA, 0x5F])  // one unit: resolves to the UDS answer (bytes) or null (no answer)
 *   link.functional(0x19, [0x02, 0x0C])      // every unit (0xDF): resolves to { address: answer } once they are quiet
 *   link.state()                              // 'none' (no link on this head unit), 'asleep' (car left, see below), 'ok'
 *
 * Only the requests in allowed() go out: reads (22, 19 02/04/06 and the fault memory read), and one write, the ambient
 * light's colour on the body module (2E DA5E / 2E E3D1), which the light itself gives back to the car after the
 * seconds it is sent with. Anything else is refused here, before it reaches the car.
 *
 * Sleep guard: once the car says nobody is in it (locked and left) or the head unit says nobody is using it, for 60 s,
 * nothing is sent: a request keeps the car awake and drains its battery.
 *
 * The native SOME/IP binding takes one call at a time from a fresh tick (calls inside other promise chains can hang
 * it), so every native call goes through one queue.
 */
var fs = require('fs');
var path = require('path');

var TASU = 'com.harman.infotainment.systemfunctions.tasu.tasu.InternalTasu';
var TASU_INSTANCE = 'SystemFunctionsInternalTasuInst1';
var CONDITION = 'de.bmw.infrastructure.VehicleCondition';
var POWER = 'de.bmw.infotainment.lifecycle.lifecycle.Lifecycle';
var TESTER = 0xF2;
var ALL = 0xDF;
var BDC = 0x40;
var GRACE_MS = 60000;
var CALL_MS = 15000;
// one request: at most this long, even when the unit keeps saying it is still working (7F xx 78)
var MAX_WAIT_MS = 25000;

// The car's state (VehicleCondition): 1-3 = nobody in the car (parked, locked and left).
var STATES = { PARKEN_BN_NIO: 1, PARKEN_BN_IO: 2, STANDFUNKTIONEN_KUNDE_NICHT_IM_FZG: 3, WOHNEN: 5,
    PRUEFEN_ANALYSE_DIAGNOSE: 7, FAHRBEREITSCHAFT_HERSTELLEN: 8, FAHREN: 10, FAHRBEREITSCHAFT_BEENDEN: 12 };
// The head unit's power: someone using it (screen on for a person) or on its way to sleep.
var POWER_ON = { ICONIC_EXPERIENCE_MODE: 60, FOND_LOCK: 80, WELCOME_SCREEN: 90, GOODBYE_SCREEN: 92, FULL_ON_USER_ON: 99,
    ENTERTAINMENT_MODE_USER_ON: 100 };
var POWER_OFF = { SLEEP_MODE_ALL_OFF: 0, POWERDOWN_MODE_USER_OFF: 7, FLASH_MODE_USER_OFF: 8, SLEEPDELAY_MODE_USER_OFF: 9,
    RESET_MODE_USER_OFF: 15, SHUTDOWN_MODE_USER_OFF: 34, TEMPSHUTDOWN_USER_OFF: 47, COMMUNICATION_MODE_USER_OFF: 50,
    FETRAWE_USER_OFF: 70 };

var LIGHT_WRITES = [[0xDA, 0x5E], [0xE3, 0xD1]];

function byte(b) { return typeof b === 'number' && b >= 0 && b <= 255 && Math.floor(b) === b; }

/** True when the request may go to the car (see the top of the file). */
function allowed(target, sid, data) {
    if (!byte(target) || !byte(sid) || !Array.isArray(data) || !data.every(byte)) return false;
    if (sid === 0x22) return target !== ALL && data.length >= 2 && data.length % 2 === 0 && data.length <= 16;
    if (sid === 0x19) return data.length >= 1 && (data[0] === 0x02 || ((data[0] === 0x04 || data[0] === 0x06) && target !== ALL));
    if (sid === 0x2E) {
        if (target !== BDC || data.length !== 9) return false;
        if (!LIGHT_WRITES.some(function (d) { return d[0] === data[0] && d[1] === data[1]; })) return false;
        // every light (address 0); on with a time of at most 4 minutes, so the car always takes its light back,
        // or all 0 (back to the car's own colour now)
        var on = data[3], bright = data[4], seconds = data[8];
        if (data[2] !== 0) return false;
        if (on === 0) return data.slice(3).every(function (b) { return b === 0; });
        return on === 1 && bright <= 100 && seconds >= 1 && seconds <= 240 && data[5] <= 0xFE && data[6] <= 0xFE && data[7] <= 0xFE;
    }
    return false;
}

function stateOf(v) {
    var x = v && v.statusConditionVehicle;
    var n = typeof x === 'number' ? x : STATES[x];
    return n >= 1 && n <= 12 ? n : undefined;
}

function powerOf(v) {
    var x = v && typeof v === 'object' ? (v.powerStateDetailed !== undefined ? v.powerStateDetailed : v.value) : v;
    if (typeof x === 'number') {
        if (Object.keys(POWER_ON).some(function (k) { return POWER_ON[k] === x; })) return true;
        if (Object.keys(POWER_OFF).some(function (k) { return POWER_OFF[k] === x; })) return false;
        return undefined;
    }
    if (POWER_ON[x] !== undefined) return true;
    if (POWER_OFF[x] !== undefined) return false;
    return undefined;
}

function bytesOf(b) {
    if (!b) return [];
    if (Buffer.isBuffer(b) || b instanceof Uint8Array) return Array.prototype.slice.call(b);
    if (Array.isArray(b)) return b.slice();
    if (b.data) return bytesOf(b.data);
    return [];
}

/** The folder the installer wrote this app's SOME/IP interface descriptions into. */
function interfaceFile(iface) {
    var name = iface.replace(/\./g, '_') + '.json';
    var dirs = [path.join(__dirname, 'someipInterfaces'), path.join(__dirname, '..', 'someipInterfaces'),
        path.join(__dirname, '..', '..', 'someipInterfaces')];
    for (var i = 0; i < dirs.length; i++) {
        var f = path.join(dirs[i], name);
        if (fs.existsSync(f)) return f;
    }
    return null;
}

function Link(log, native) {
    this.log = log;
    this.native = native;
    this.queue = [];
    this.running = false;
    this.tasu = null;
    this.waiters = [];
    this.carState = undefined;
    this.leftSince = 0;
    this.offSince = 0;
    this.heldCount = 0;
    this.error = null;
}

/** Runs fn (returns a promise) after every native call before it, each from a fresh tick. */
Link.prototype.call = function (fn) {
    var self = this;
    return new Promise(function (resolve, reject) {
        self.queue.push({ fn: fn, resolve: resolve, reject: reject });
        self.pump();
    });
};

Link.prototype.pump = function () {
    var self = this;
    if (self.running || !self.queue.length) return;
    var job = self.queue.shift();
    self.running = true;
    setImmediate(function () {
        var done = function () { self.running = false; self.pump(); };
        var p;
        try { p = Promise.resolve(job.fn()); } catch (e) { p = Promise.reject(e); }
        // a native call that never answers must not hold every later one
        var timer;
        var late = new Promise(function (resolve, reject) {
            timer = setTimeout(function () { reject(new Error('no answer from the head unit in 15 s')); }, CALL_MS);
        });
        Promise.race([p, late]).then(function (v) { clearTimeout(timer); done(); job.resolve(v); },
            function (e) { clearTimeout(timer); done(); job.reject(e); });
    });
};

Link.prototype.proxy = function (iface, instance) {
    var self = this;
    var file = interfaceFile(iface);
    if (!file) return Promise.reject(new Error('no interface description for ' + iface));
    var config;
    try { config = JSON.parse(fs.readFileSync(file, 'utf8')); } catch (e) { return Promise.reject(e); }
    return self.call(function () {
        return self.native.buildProxy(config, String(instance)).then(function (p) { return p.init().then(function () { return p; }); });
    });
};

Link.prototype.subscribe = function (p, name, fn) {
    var self = this;
    return self.call(function () {
        return p.subscribe({ name: name, onReceive: function (v) {
            try { fn(v); } catch (e) { self.log.warn('car link ' + name + ': ' + e); }
        } });
    });
};

/** Watches a field (and reads it once when it has a getter); never rejects. */
Link.prototype.watch = function (iface, instance, fields, fn) {
    var self = this;
    return self.proxy(iface, instance).then(function (p) {
        return Promise.all(fields.map(function (f) {
            return self.subscribe(p, f, fn).catch(function (e) { self.log.info('car link: ' + f + ' not watched (' + e + ')'); })
                .then(function () { return self.call(function () { return p.getValue ? p.getValue(f, 3000) : null; }); })
                .then(function (v) { if (v !== null && v !== undefined) fn(v); }, function () { /* no getter */ });
        }));
    }).catch(function (e) { self.log.info('car link: ' + iface + ' not watched (' + e + ')'); });
};

Link.prototype.start = function () {
    var self = this;
    var now = function () { return Date.now(); };
    var guards = [
        self.watch(CONDITION, '1', ['VehicleCondition', 'vehicleConditionNoCrc'], function (v) {
            var n = stateOf(v);
            if (n === undefined) return;
            if (self.carState === undefined) self.log.info('car link: car state ' + n);
            self.carState = n;
            var left = n >= 1 && n <= 3;
            if (left && !self.leftSince) self.leftSince = now();
            if (!left) self.leftSince = 0;
        }),
        self.watch(POWER, 'Front', ['powerStateDetailed'], function (v) {
            // only a known off state starts the wait; any other state (also one we do not know) means it is in use
            var on = powerOf(v);
            if (on === false) { if (!self.offSince) self.offSince = now(); } else self.offSince = 0;
        }),
    ];
    var tasu = self.proxy(TASU, TASU_INSTANCE).then(function (p) {
        return self.subscribe(p, 'sendTasuResponse', function (v) { self.answer(v); }).then(function () {
            self.tasu = p;
            self.log.info('car link ready');
        });
    }).catch(function (e) {
        self.error = String(e && e.message ? e.message : e);
        self.log.warn('car link: ' + self.error);
    });
    return Promise.all(guards.concat([tasu]));
};

/** True while the car or the head unit has said nobody is there, for longer than the grace. */
Link.prototype.asleep = function () {
    var t = Date.now();
    var ignition = this.carState !== undefined && this.carState >= 7;
    return (!!this.leftSince && t - this.leftSince >= GRACE_MS) || (!!this.offSince && !ignition && t - this.offSince >= GRACE_MS);
};

Link.prototype.state = function () {
    if (!this.tasu) return 'none';
    return this.asleep() ? 'asleep' : 'ok';
};

/** One frame from the transport: [2] 7F = refused by the transport, [6] = the answering unit, UDS from [9]. */
Link.prototype.answer = function (v) {
    var err = v && v.errorCode;
    if (err !== undefined && err !== 'NO_ERROR' && err !== 0) return;
    var b = bytesOf(v && v.udsResponse !== undefined ? v.udsResponse : v);
    if (b.length < 10 || b[2] === 0x7F) return;
    var frame = { unit: b[6], uds: b.slice(9) };
    this.waiters.slice().forEach(function (w) { w(frame); });
};

/** Hands one request to the transport; a "busy" verdict is tried again after 1, 2, 3 and 4 s. */
Link.prototype.send = function (target, sid, data) {
    var self = this;
    var attempt = 0;
    var once = function () {
        return self.call(function () {
            return self.tasu.callMethod('sendTasuRequest', {
                sourceAddress: TESTER, targetAddress: target, serviceID: sid, subroutineID: 0,
                udsDataLength: data.length, udsData: Buffer.from(data), deadlockTime: 0,
            }, 8000);
        }).then(function (r) {
            var v = r && typeof r === 'object' ? (r.TasuErrorEnum || Object.keys(r).map(function (k) { return r[k]; })
                .filter(function (x) { return typeof x === 'string'; })[0]) : r;
            var verdict = v === undefined ? 'NO_ERROR' : String(v);
            if (/TEMPORARILY_NOT_ACCEPTED|BUSY/i.test(verdict) && attempt < 4) {
                attempt++;
                return new Promise(function (res) { setTimeout(res, 1000 * attempt); }).then(once);
            }
            if (verdict !== 'NO_ERROR' && verdict !== 'REQUEST_PENDING' && verdict !== '0' && verdict !== '1') {
                throw new Error('the car link refused the request (' + verdict + ')');
            }
        });
    };
    return once();
};

/** Is this frame the answer to (sid, data)? Answers name what they answer, so another app's answers are left alone. */
function answers(frame, sid, data) {
    var u = frame.uds;
    if (u[0] === 0x7F) return u[1] === sid;
    if (u[0] !== sid + 0x40) return false;
    if (sid === 0x22 || sid === 0x2E) return u[1] === data[0] && u[2] === data[1];
    if (sid === 0x19) return u[1] === data[0];
    return true;
}

function ready(self, target, sid, data) {
    if (!self.tasu) return Promise.reject(new Error('no car link on this head unit'));
    if (!allowed(target, sid, data)) return Promise.reject(new Error('not allowed: ' + sid.toString(16)));
    if (self.asleep()) {
        if (!self.heldCount++) self.log.info('car link: the car is left, nothing sent so it can sleep');
        return Promise.resolve(false);
    }
    self.heldCount = 0;
    return Promise.resolve(true);
}

/** One unit. Resolves to its UDS answer, or null when it gave none (or the car is left to sleep). */
Link.prototype.physical = function (target, sid, data, opts) {
    var self = this;
    var waitMs = (opts && opts.waitMs) || 4000;
    return ready(self, target, sid, data || []).then(function (go) {
        if (!go) return null;
        return new Promise(function (resolve, reject) {
            var timer = null;
            var pending = false;
            var hard = setTimeout(function () { finish(null); }, MAX_WAIT_MS);
            var finish = function (v) {
                clearTimeout(timer); clearTimeout(hard);
                self.waiters = self.waiters.filter(function (w) { return w !== listen; });
                resolve(v);
            };
            var listen = function (f) {
                if (f.unit !== target || !answers(f, sid, data)) return;
                // 7F sid 78: still working on it, wait longer
                if (f.uds[0] === 0x7F && f.uds[2] === 0x78) {
                    pending = true;
                    clearTimeout(timer);
                    timer = setTimeout(function () { finish(null); }, 10000);
                    return;
                }
                finish(f.uds);
            };
            self.waiters.push(listen);
            self.send(target, sid, data).then(function () {
                if (!pending) timer = setTimeout(function () { finish(null); }, waitMs);
            }, function (e) {
                clearTimeout(hard);
                self.waiters = self.waiters.filter(function (w) { return w !== listen; });
                reject(e);
            });
        });
    });
};

/** Every unit (0xDF). Resolves to { unit address: final answer } once none came for idleMs (at most maxMs). */
Link.prototype.functional = function (sid, data, opts) {
    var self = this;
    var idleMs = (opts && opts.idleMs) || 4000;
    var maxMs = (opts && opts.maxMs) || 25000;
    var onAnswer = opts && opts.onAnswer;
    return ready(self, ALL, sid, data || []).then(function (go) {
        if (!go) return {};
        return new Promise(function (resolve, reject) {
            var got = {};
            var idle = null;
            var hard = null;
            var finish = function () {
                clearTimeout(idle); clearTimeout(hard);
                self.waiters = self.waiters.filter(function (w) { return w !== listen; });
                resolve(got);
            };
            var kick = function (ms) { clearTimeout(idle); idle = setTimeout(finish, ms); };
            var listen = function (f) {
                if (!answers(f, sid, data)) return;
                var pending = f.uds[0] === 0x7F && f.uds[2] === 0x78;
                if (!pending || got[f.unit] === undefined) got[f.unit] = f.uds;
                if (!pending && onAnswer) {
                    try { Promise.resolve(onAnswer(Object.keys(got).length)).catch(function () { /* the screen's problem */ }); } catch (e) { /* the screen's problem */ }
                }
                kick(pending ? 10000 : idleMs);
            };
            self.waiters.push(listen);
            self.send(ALL, sid, data).then(function () {
                if (!idle) kick(idleMs + 2000);
                hard = setTimeout(finish, maxMs);
            }, function (e) {
                self.waiters = self.waiters.filter(function (w) { return w !== listen; });
                reject(e);
            });
        });
    });
};

var shared = null;

/** The app's one car link (made on first use). Never throws: without the native binding it stays 'none'. */
function open(log) {
    // a link whose set-up ended without the diagnostic service (head unit not ready yet) is made again
    if (shared && shared.settled && !shared.tasu && shared.native && Date.now() - shared.settled > 5000) shared = null;
    if (shared) return shared;
    var native = null;
    try { native = require('someip'); } catch (e) { native = null; }
    var link = new Link(log, native);
    var settle = function () { link.settled = Date.now(); return link; };
    if (!native) {
        link.error = 'no SOME/IP on this head unit';
        link.ready = Promise.resolve(link);
    } else {
        var started;
        try { started = link.start(); } catch (e) { started = Promise.reject(e); }
        link.ready = Promise.resolve(started).then(settle, function (e) {
            link.error = String(e && e.message ? e.message : e);
            return settle();
        });
    }
    shared = link;
    return link;
}

/** Tests only: forget the shared link. */
function reset() { shared = null; }

module.exports = { open: open, reset: reset, allowed: allowed, stateOf: stateOf, powerOf: powerOf, answers: answers,
    TASU: TASU, TASU_INSTANCE: TASU_INSTANCE, CONDITION: CONDITION, POWER: POWER, BDC: BDC, ALL: ALL };
