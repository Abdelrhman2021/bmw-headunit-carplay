'use strict';
/*
 * MAX Screen runtime (our own code): starts an app on the car's app platform and gives it a small screen API.
 * Runs on the head unit's Node 8: no newer syntax (no ?. or ??), no dependencies but the oap-sdk the app hands in.
 *
 *   const sdk = require('oap-sdk');
 *   require('./screen').run(sdk, { main: 'MAIN', start: function (ui) { ... } });
 *
 * ui.text(name, value)            a label's text, or an info row's value (plain ASCII; longer text is cut)
 * ui.caption(name, value)         an item's own text at run time (a button's label; plain ASCII)
 * ui.visible(name, on)            show or hide an item
 * ui.open(screen)                 open one of the app's screens
 * ui.onClick(name, fn)            a button press
 * ui.id8                          true on iDrive 8 (its description carries the EMX_HMI_ID8 marker)
 * ui.log.info/warn/error(...)     the app's log
 *
 * The platform wipes an app's data after a crash and uninstalls it after a second one, so nothing here may throw:
 * every call is caught, logged and given up after 4 s.
 */

var MAX_TEXT = 300;

function makeLog(sdk) {
    var base = null;
    try { base = sdk && sdk.logging && sdk.logging.getSDKLogger ? sdk.logging.getSDKLogger() : null; } catch (e) { base = null; }
    function line(level, args) {
        var text = Array.prototype.slice.call(args).map(function (a) {
            return a && a.stack ? a.stack : (typeof a === 'string' ? a : JSON.stringify(a));
        }).join(' ');
        try {
            if (base && typeof base[level] === 'function') base[level]('[emx] ' + text);
            else console.log('[' + level + '] [emx] ' + text);
        } catch (e) { /* logging never throws */ }
    }
    return {
        info: function () { line('info', arguments); },
        warn: function () { line('warn', arguments); },
        error: function () { line('error', arguments); },
    };
}

/** Plain printable ASCII (the HMI's Text cells are not a safe Unicode transport), at most MAX_TEXT long. */
function ascii(value) {
    var text = String(value === undefined || value === null ? '' : value).replace(/[^\x20-\x7e]/g, '?');
    return text.length > MAX_TEXT ? text.slice(0, MAX_TEXT - 3) + '...' : text;
}

function guarded(log, what, work) {
    var timer;
    var slow = new Promise(function (resolve) {
        timer = setTimeout(function () { log.warn(what + ': no answer from the HMI after 4 s'); resolve(); }, 4000);
    });
    var done = Promise.resolve().then(work).catch(function (e) { log.warn(what + ': ' + (e && e.message ? e.message : e)); });
    return Promise.race([done, slow]).then(function (v) { clearTimeout(timer); return v; });
}

function Ui(rhmi, log, kinds) {
    this.rhmi = rhmi;
    this.log = log;
    this.kinds = kinds || {};
    this.id8 = !!(rhmi && rhmi.getByName && rhmi.getByName('EMX_HMI_ID8'));
}
Ui.prototype.comp = function (name) {
    var c = null;
    try { c = this.rhmi.getByName(name); } catch (e) { c = null; }
    if (!c) this.log.warn('no screen item named ' + name);
    return c;
};
Ui.prototype.text = function (name, value) {
    var c = this.comp(name);
    if (!c) return Promise.resolve();
    // a label's own text, or the value column of an info row (iDrive 8 names its row cells differently)
    var cell = this.kinds[name] === 'label' ? 'Text' : (this.id8 ? 'FrequencyText' : 'Text2ndCol');
    var text = ascii(value);
    return guarded(this.log, 'text ' + name, function () { return c.setValue(0, cell, text, 'Text'); });
};
Ui.prototype.caption = function (name, value) {
    var c = this.comp(name);
    if (!c) return Promise.resolve();
    // an item's own text, set at run time (a button's label, an info row's name, a label's text)
    var kind = this.kinds[name];
    var cell = kind === 'label' ? 'Text' : (this.id8 ? 'PrimaryText' : (kind === 'info' ? 'Text1stCol' : 'Text'));
    var text = ascii(value);
    return guarded(this.log, 'caption ' + name, function () { return c.setValue(0, cell, text, 'Text'); });
};
Ui.prototype.visible = function (name, on) {
    var c = this.comp(name);
    if (!c) return Promise.resolve();
    return guarded(this.log, 'visible ' + name, function () { return c.setProperty('Visible', on ? 1 : 0, 'UInt'); });
};
Ui.prototype.open = function (screen) {
    var rhmi = this.rhmi;
    return guarded(this.log, 'open ' + screen, function () { return rhmi.openState(screen); });
};
Ui.prototype.onClick = function (name, fn) {
    var c = this.comp(name), log = this.log;
    if (!c || !c.on) return;
    c.on('action', function (event) {
        log.info('press ' + name);
        Promise.resolve().then(function () { return fn(event || {}); }).catch(function (e) { log.error('press ' + name, e); });
    });
};

/**
 * Starts the app. opts: { main: first screen name, start: function (ui) (may return a promise) }.
 * Returns a promise that never rejects.
 */
function run(sdk, opts) {
    var log = makeLog(sdk);
    process.on('uncaughtException', function (e) { log.error('uncaught', e); });
    process.on('unhandledRejection', function (e) { log.error('unhandled', e); });
    return Promise.resolve().then(function () {
        var app = new sdk.OnlineApp();
        var active = function () {
            return Promise.resolve().then(function () { return app.registerActive(); })
                .then(function () { log.info('active'); }).catch(function (e) { log.warn('registerActive: ' + e); });
        };
        // report the app active as soon as its status channel is up, or the platform stops it again
        app.on('appStatusProxyReady', active);
        app.on('shutdown', function () { log.info('shutdown asked'); setTimeout(function () { process.exit(0); }, 200); });
        return Promise.resolve(app.start()).then(function () {
            active();
            var rhmi = app.rhmiApplication;
            if (!rhmi) {
                // no screens this start (the platform's own reasons): stay up and idle, never crash
                log.error('no RHMI application: nothing to show; idle');
                return null;
            }
            var kinds = {};
            try {
                var spec = JSON.parse(require('fs').readFileSync(require('path').join(__dirname, 'app-spec.json'), 'utf8'));
                kinds = spec.kinds || {};
            } catch (e) { log.warn('app-spec.json: ' + e); }
            var ui = new Ui(rhmi, log, kinds);
            var mainState = ui.comp(opts.main);
            var entries = [];
            try {
                var desc = JSON.parse(require('fs').readFileSync(require('path').join(__dirname, '..', 'rhmiData', 'application.json'), 'utf8'));
                entries = ((desc.application && desc.application.entryPoints) || []).map(function (e) { return e.uuid; });
            } catch (e) { log.warn('rhmiData/application.json: ' + e); }
            var mapped = {};
            entries.forEach(function (uuid) {
                mapped[uuid] = Promise.resolve().then(function () { return rhmi.mapEntryState(uuid, mainState); })
                    .then(function () { return true; }).catch(function (e) { log.error('map entry', e); return false; });
            });
            var opening = null;
            var openEntry = function (uuid, tries) {
                if (opening) return opening;
                var again = false;
                opening = Promise.resolve(mapped[uuid])
                    .then(function (ok) { return ok ? null : rhmi.mapEntryState(uuid, mainState); })
                    .then(function () { return rhmi.openEntryState(uuid); })
                    .catch(function (e) {
                        // right after a tap started the app the HMI can still refuse the state: ask again shortly
                        if (tries > 1 && /INVALID/.test(String(e && e.message ? e.message : e))) again = true;
                        else log.error('open entry', e);
                    })
                    .then(function () {
                        opening = null;
                        if (again) setTimeout(function () { openEntry(uuid, tries - 1); }, 800);
                    });
                return opening;
            };
            app.on('entryPointExecute', function (uuid) { log.info('tile pressed'); openEntry(uuid, 3); });
            if (rhmi.on) {
                rhmi.on('applicationStackChanged', function (stack) {
                    var shown = !!(stack && Object.keys(stack).length && ('ROOT_APP' in stack));
                    Promise.resolve().then(function () { return shown ? app.registerHmiVisible() : app.unregisterHmiVisible(); })
                        .catch(function (e) { log.warn('hmi visible: ' + e); });
                });
            }
            return Promise.resolve().then(function () { return opts.start(ui); })
                .catch(function (e) { log.error('app start', e); })
                .then(function () { return ui; });
        });
    }).catch(function (e) {
        log.error('start failed: idle', e);
        return null;
    });
}

module.exports = { run: run, ascii: ascii, Ui: Ui, MAX_TEXT: MAX_TEXT };
