'use strict';
/*
 * Converter section of the E-Sys MAX app (our own code; Node 8 on the head unit): tyre pressure, distance, fuel use,
 * temperature, torque, power and volume. Pick one, type a number, the other unit shows as you type. Offline, tiny.
 */
var conv = require('./convert');

function start(ui) {
    var pair = conv.UNITS[0];
    var swapped = false;
    var typed = '';

    function refresh() {
        var from = swapped ? pair.b : pair.a, to = swapped ? pair.a : pair.b;
        var n = conv.parse(typed);
        var out = n === null ? '-' : conv.format(swapped ? pair.toA(n) : pair.toB(n));
        return Promise.all([
            ui.caption('rowFrom', from), ui.text('rowFrom', typed === '' ? '-' : typed),
            ui.caption('rowTo', to), ui.text('rowTo', out),
        ]);
    }

    conv.UNITS.forEach(function (unit, i) {
        ui.onClick('conv' + (i + 1), function () {
            pair = unit;
            swapped = false;
            typed = '';
            ui.log.info('convert ' + unit.a + ' / ' + unit.b);
            return refresh().then(function () { return ui.open('CONVERT'); });
        });
    });
    var keys = { keyDot: '.', keySign: 'sign', keyDel: 'del', keyClear: 'clear' };
    for (var d = 0; d <= 9; d++) keys['key' + d] = String(d);
    Object.keys(keys).forEach(function (name) {
        ui.onClick(name, function () { typed = conv.press(typed, keys[name]); return refresh(); });
    });
    ui.onClick('keySwap', function () {
        // the result becomes the new input, so a swap keeps the same amount
        var n = conv.parse(typed);
        var out = n === null ? null : (swapped ? pair.toA(n) : pair.toB(n));
        swapped = !swapped;
        typed = out === null || !isFinite(out) ? '' : conv.format(out);
        return refresh();
    });
    return refresh();
}

module.exports = { start: start };
