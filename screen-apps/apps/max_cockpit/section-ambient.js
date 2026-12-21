'use strict';
/*
 * Ambient light section of MAX Cockpit (our own code; Node 8 on the head unit): any colour on the cabin's ambient light,
 * at the brightness picked, through the body module (BDC). Each colour is sent to every light of both light buses at once
 * (address 0 on each bus) with a time on it: after SECONDS the lights go back to the car's own colour by themselves, so
 * the car always takes them back, even when the app stops. "Car's own colour" gives them back at once. Nothing is coded:
 * the car's settings never change.
 */
var carlink = require('./carlink');

var BDC = 0x40;
var WRITES = [[0xDA, 0x5E], [0xE3, 0xD1]];
var SECONDS = 240;
var COLOURS = {
    white: [0xFE, 0xFE, 0xFE], red: [0xFE, 0x00, 0x00], orange: [0xFE, 0x50, 0x00], amber: [0xFE, 0x96, 0x00],
    yellow: [0xFE, 0xE6, 0x00], green: [0x00, 0xFE, 0x20], cyan: [0x00, 0xFE, 0xE6], blue: [0x00, 0x30, 0xFE],
    purple: [0x8C, 0x00, 0xFE], pink: [0xFE, 0x10, 0xA0],
};
var BRIGHT = { b25: 25, b50: 50, b75: 75, b100: 100 };
var SAYS = ['pick', 'on', 'back', 'noLink', 'asleep', 'error', 'busy'];

/** The write for one bus: address 0 (every light), on, brightness, red, green, blue, seconds. Off: all 0 (car's colour). */
function request(bus, rgb, bright) {
    var w = WRITES[bus];
    if (!rgb) return [w[0], w[1], 0, 0, 0, 0, 0, 0, 0];
    return [w[0], w[1], 0, 1, bright, Math.min(rgb[0], 0xFE), Math.min(rgb[1], 0xFE), Math.min(rgb[2], 0xFE), SECONDS];
}

function start(ui) {
    var colour = null;
    var bright = 75;
    var busy = false;
    var say = function (which) { return Promise.all(SAYS.map(function (s) { return ui.visible('say_' + s, s === which); })); };
    // the colour itself shows in the cabin (the screen's own text cells take only plain ASCII, no colour names)
    var shown = function () { return ui.text('rowBright', bright + ' %'); };
    /** Sends rgb (null: the car's colour) to both buses; true when at least one bus took it. */
    var send = function (rgb) {
        if (busy) return say('busy');
        busy = true;
        var free = function () { busy = false; };
        var link = carlink.open(ui.log);
        return link.ready.then(function () {
            var state = link.state();
            if (state !== 'ok') return say(state === 'asleep' ? 'asleep' : 'noLink');
            var took = 0;
            var one = function (bus, tries) {
                return link.physical(BDC, 0x2E, request(bus, rgb, bright)).then(function (uds) {
                    if (uds && uds[0] === 0x6E) { took++; return null; }
                    if (uds && uds[0] === 0x7F && uds[2] === 0x21 && (tries || 0) < 3) {
                        return new Promise(function (r) { setTimeout(r, 500); }).then(function () { return one(bus, (tries || 0) + 1); });
                    }
                    return null;
                }, function (e) { ui.log.warn('ambient bus ' + (bus + 1) + ': ' + (e && e.message ? e.message : e)); });
            };
            // one write at a time: the body module takes one request at a time
            return one(0).then(function () { return one(1); }).then(function () {
                ui.log.info('ambient ' + (rgb ? 'colour' : 'back to the car') + ': ' + took + ' of 2 buses took it');
                if (!took) return say('error');
                return say(rgb ? 'on' : 'back');
            });
        }).catch(function (e) {
            ui.log.warn('ambient: ' + (e && e.message ? e.message : e));
            return say('error');
        }).then(free, free);
    };
    Object.keys(COLOURS).forEach(function (name) {
        ui.onClick('c_' + name, function () {
            colour = name;
            return shown().then(function () { return send(COLOURS[name]); });
        });
    });
    Object.keys(BRIGHT).forEach(function (name) {
        ui.onClick(name, function () {
            bright = BRIGHT[name];
            return shown().then(function () { return colour ? send(COLOURS[colour]) : null; });
        });
    });
    ui.onClick('carColour', function () {
        colour = null;
        return shown().then(function () { return send(null); });
    });
    return Promise.all([shown(), say('pick')]);
}

module.exports = { start: start, request: request, COLOURS: COLOURS, SECONDS: SECONDS };
