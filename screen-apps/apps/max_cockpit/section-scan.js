'use strict';
/*
 * Car faults section of MAX Cockpit (our own code; Node 8 on the head unit): reads the fault memory of every control
 * unit through the car link (19 02, the faults stored now), and shows each with its unit and code. Reads only:
 * it never clears or changes anything in the car.
 */
var carlink = require('./carlink');

var ROWS = 12;
var SAYS = ['idle', 'reading', 'none', 'found', 'noLink', 'asleep', 'error'];
// stored now (confirmed) and found on this or the last drive (pending): what a workshop scan lists
var MASK = 0x0C;

/** The usual BMW units by address; any other shows its address. */
var UNITS = {
    0x01: 'ACSM', 0x0D: 'TRSVC', 0x10: 'ZGM', 0x12: 'DME', 0x13: 'DME2', 0x18: 'EGS', 0x1C: 'ICM', 0x29: 'DSC',
    0x2A: 'EMF', 0x30: 'EPS', 0x37: 'RDME', 0x38: 'EKPS', 0x40: 'BDC', 0x56: 'FZD', 0x5D: 'KAFAS', 0x60: 'KOMBI',
    0x61: 'HKFM', 0x63: 'HU', 0x64: 'PDC', 0x67: 'ZBE', 0x6D: 'SMBF', 0x72: 'FLER', 0x73: 'FLEL', 0x78: 'IHKA',
};

function hex2(n) { return (n < 16 ? '0' : '') + n.toString(16).toUpperCase(); }

function unitName(addr) { return UNITS[addr] || ('0x' + hex2(addr)); }

/** 59 02 <mask> then 4 bytes a fault (code, 3 bytes; status): [{ code: '801C20', status }] or null for a refusal. */
function parse(uds) {
    if (!uds || uds[0] !== 0x59 || uds[1] !== 0x02) return null;
    var list = [];
    for (var i = 3; i + 3 < uds.length; i += 4) {
        var code = hex2(uds[i]) + hex2(uds[i + 1]) + hex2(uds[i + 2]);
        if (code !== '000000') list.push({ code: code, status: uds[i + 3] });
    }
    return list;
}

/** Every fault of every answer, sorted by unit address: [{ unit, code, text }]. */
function collect(answers, meaning) {
    var out = [];
    Object.keys(answers).map(Number).sort(function (a, b) { return a - b; }).forEach(function (addr) {
        var list = parse(answers[addr]) || [];
        list.forEach(function (f) { out.push({ unit: addr, code: f.code, text: meaning(f.code) }); });
    });
    return out;
}

function start(ui) {
    var busy = false;
    // No fault texts ship with this open version: the code and its unit show; look the code up in your own tool.
    var meaning = function () { return ''; };
    var say = function (which) { return Promise.all(SAYS.map(function (s) { return ui.visible('say_' + s, s === which); })); };
    var rows = function (list) {
        var work = [];
        for (var i = 0; i < ROWS; i++) {
            var f = list[i];
            work.push(ui.visible('row' + (i + 1), !!f));
            if (f) {
                work.push(ui.caption('row' + (i + 1), unitName(f.unit) + '  ' + f.code.slice(0, 2) + ' ' + f.code.slice(2, 4) + ' ' + f.code.slice(4)));
                work.push(ui.text('row' + (i + 1), f.text || '-'));
            }
        }
        var more = list.length - ROWS;
        work.push(ui.text('more', more > 0 ? '+' + more : ''), ui.visible('more', more > 0));
        return Promise.all(work);
    };
    ui.onClick('read', function () {
        if (busy) return null;
        busy = true;
        var free = function () { busy = false; };
        var link = carlink.open(ui.log);
        return Promise.all([say('reading'), ui.text('count', '0'), rows([])]).then(function () { return link.ready; }).then(function () {
            var state = link.state();
            if (state !== 'ok') return say(state === 'asleep' ? 'asleep' : 'noLink');
            return link.functional(0x19, [0x02, MASK], {
                onAnswer: function (n) { return ui.text('count', String(n)); },
            }).then(function (answers) {
                var list = collect(answers, meaning);
                var units = Object.keys(answers).length;
                ui.log.info('fault scan: ' + units + ' units, ' + list.length + ' faults');
                return Promise.all([ui.text('count', String(units)), rows(list), say(list.length ? 'found' : 'none')]);
            });
        }).catch(function (e) {
            ui.log.warn('fault scan: ' + (e && e.message ? e.message : e));
            return say('error');
        }).then(free, free);
    });
    return Promise.all([say('idle'), rows([])]);
}

module.exports = { start: start, parse: parse, collect: collect, unitName: unitName };
