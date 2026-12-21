'use strict';
/*
 * Battery check section of the E-Sys MAX app (our own code; Node 8 on the head unit): type the battery voltage (from
 * E-Sys MAX or a meter), see its charge and whether it is safe to code. With a charger on, it checks the charger holds
 * the voltage coding needs. Offline, no data file. It never reads the car itself.
 */
var battery = require('./battery');

var VERDICTS = ['type', 'odd', 'good', 'low', 'flat', 'chGood', 'chLow', 'chHigh'];

function start(ui) {
    var typed = '';
    var charger = false;

    function refresh() {
        var volts = battery.parse(typed);
        var v = battery.verdict(volts, charger);
        var showCharge = !charger && v !== 'type' && v !== 'odd';
        var work = [
            ui.text('rowVolts', typed === '' ? '-' : typed + ' V'),
            ui.text('chargerOn', charger ? 'OK' : ''),
            ui.text('rowCharge', showCharge ? battery.charge(volts) + ' %' : '-'),
            ui.visible('rowCharge', showCharge),
        ];
        VERDICTS.forEach(function (name) { work.push(ui.visible('say_' + name, name === v)); });
        return Promise.all(work);
    }

    var keys = { keyDot: '.', keyDel: 'del', keyClear: 'clear' };
    for (var d = 0; d <= 9; d++) keys['key' + d] = String(d);
    Object.keys(keys).forEach(function (name) {
        ui.onClick(name, function () { typed = battery.press(typed, keys[name]); return refresh(); });
    });
    ui.onClick('chargerOn', function () { charger = !charger; return refresh(); });
    return refresh();
}

module.exports = { start: start };
