'use strict';
/*
 * MAX Cockpit for the car's screen (our own code; Node 8 on the head unit). One tile, one menu, every tool one tap away:
 * this car (VIN, short VIN, model year, screen), the car's faults read live, ambient light colours, coding list, battery check, coding checklist, converter,
 * about. A new tool is one more section: section-<name>.js exporting start(ui), its screens and texts named with its own
 * prefix, and a menu button.
 *
 * Free and open source (GPL-3.0-only, part of NBT CarPlay): works alone, no server, no network. Car faults only reads;
 * Ambient light sends a timed colour that the car drops by itself after 4 minutes (carlink.js lets nothing else
 * through). A section that fails is left out; the rest works.
 */
var sdk = require('oap-sdk');
var screen = require('./screen');
var vin = require('./vin');

var VERSION = require('./app-spec.json').version;

/** The menu: button name -> [screen name prefix, section module]. */
var SECTIONS = [
    ['goScan', 'S_', './section-scan'],
    ['goAmbient', 'A_', './section-ambient'],
    ['goCodings', 'L_', './section-codings'],
    ['goBattery', 'B_', './section-battery'],
    ['goChecklist', 'K_', './section-checklist'],
    ['goConvert', 'U_', './section-convert'],
];
/** The sections that loaded. */
var loaded = [];

/** The screen API with every item and screen name given the section's prefix, so sections never clash. */
function scoped(ui, prefix) {
    return {
        id8: ui.id8,
        log: ui.log,
        text: function (name, value) { return ui.text(prefix + name, value); },
        caption: function (name, value) { return ui.caption(prefix + name, value); },
        visible: function (name, on) { return ui.visible(prefix + name, on); },
        open: function (name) { return ui.open(prefix + name); },
        onClick: function (name, fn) { return ui.onClick(prefix + name, fn); },
    };
}

function readVin(log) {
    // getVin is in the oap-sdk's public API; its shape is not documented, so a promise, a value and a callback
    // are all taken, the first answer wins, and 3 s without one shows a dash
    return new Promise(function (resolve) {
        var done = false;
        // An object with a vin field is taken too (review 2026-12-06: it showed "no VIN" for ever).
        var finish = function (value) {
            if (value && typeof value === 'object' && !Buffer.isBuffer(value) && value.vin !== undefined) value = value.vin;
            if (!done) { done = true; resolve(value); }
        };
        setTimeout(function () { finish(null); }, 3000);
        try {
            if (typeof sdk.getVin !== 'function') return finish(null);
            var r = sdk.getVin(function (err, value) { finish(err ? null : value); });
            if (r && typeof r.then === 'function') r.then(finish, function (e) { log.warn('getVin: ' + e); finish(null); });
            else if (r) finish(r);
        } catch (e) {
            log.warn('getVin: ' + e);
            finish(null);
        }
    });
}

function startSection(ui, button, prefix, file) {
    var section = null;
    try {
        section = require(file);
    } catch (e) {
        ui.log.error('section ' + prefix + ' failed to load', e);
        return ui.visible(button, false);
    }
    loaded.push(button);
    ui.onClick(button, function () { return ui.open(prefix + 'MAIN'); });
    return Promise.resolve().then(function () { return section.start(scoped(ui, prefix)); })
        .catch(function (e) { ui.log.error('section ' + prefix, e); });
}

function start(ui) {
    ui.onClick('goCar', function () { return ui.open('CAR'); });
    ui.onClick('goAbout', function () { return ui.open('ABOUT'); });
    var work = SECTIONS.map(function (s) { return startSection(ui, s[0], s[1], s[2]); });
    var vinRead = readVin(ui.log).then(function (value) { return vin.decode(value); });
    work.push(ui.text('aboutVersion', VERSION), ui.text('aboutSite', 'github.com/kdrcoding/bmw-headunit-carplay'), ui.text('aboutSupport', 'GitHub issues'),
        ui.text('carScreen', ui.id8 ? 'iDrive 8' : 'iDrive 7'));
    work.push(vinRead.then(function (info) {
        // the kind and length only, never the VIN
        ui.log.info('vin ' + (info.ok ? 'read (' + info.vin.length + ')' : 'not available'));
        return Promise.all([
            ui.text('carVin', info.ok ? info.vin : '-'),
            ui.text('carShort', info.ok ? info.short : '-'),
            ui.text('carYear', info.year ? String(info.year) : '-'),
        ]);
    }));
    return Promise.all(work);
}

screen.run(sdk, { main: 'MAIN', start: start });
