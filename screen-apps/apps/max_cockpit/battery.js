'use strict';
/*
 * The battery check's sums (our own code; Node 8): a 12 V car battery's charge from its resting voltage, and a verdict
 * for coding. Resting = engine off for at least an hour, no charger. With a charger on, coding wants 13.0 to 14.8 V.
 * The table is the usual approximate one for lead-acid and AGM batteries at about 20 C.
 */
var TABLE = [ // [volts, percent], rising
    [11.31, 0], [11.51, 10], [11.66, 20], [11.81, 30], [11.96, 40], [12.10, 50],
    [12.24, 60], [12.37, 70], [12.50, 80], [12.62, 90], [12.73, 100],
];

/** Approximate charge in percent (0..100, in steps of 5) from a resting voltage. */
function charge(volts) {
    if (volts <= TABLE[0][0]) return 0;
    if (volts >= TABLE[TABLE.length - 1][0]) return 100;
    for (var i = 1; i < TABLE.length; i++) {
        if (volts <= TABLE[i][0]) {
            var a = TABLE[i - 1], b = TABLE[i];
            var p = a[1] + (b[1] - a[1]) * (volts - a[0]) / (b[0] - a[0]);
            return Math.round(p / 5) * 5;
        }
    }
    return 100;
}

/**
 * The verdict: 'type' (nothing yet), 'odd' (not a 12 V reading), then without a charger 'good' / 'low' / 'flat',
 * with one 'chGood' / 'chLow' / 'chHigh'.
 */
function verdict(volts, charger) {
    if (volts === null || volts === undefined || !isFinite(volts)) return 'type';
    if (volts < 8 || volts > 16) return 'odd';
    if (charger) return volts < 13.0 ? 'chLow' : (volts > 14.8 ? 'chHigh' : 'chGood');
    if (volts >= 12.4) return 'good';
    return volts >= 12.0 ? 'low' : 'flat';
}

/** One key on the typed voltage: '0'..'9', '.', 'del', 'clear'. At most 5 characters (12.45). */
function press(typed, key) {
    if (key === 'clear') return '';
    if (key === 'del') return typed.slice(0, -1);
    if (typed.length >= 5) return typed;
    if (key === '.') return typed.indexOf('.') >= 0 ? typed : (typed === '' ? '0.' : typed + '.');
    if (/^\d$/.test(key)) {
        // a voltage has at most 2 digits before the point: "124" means 12.4
        if (typed.indexOf('.') < 0 && typed.length === 2) return typed + '.' + key;
        return (typed === '0' ? '' : typed) + key;
    }
    return typed;
}

function parse(typed) {
    if (!/^\d+(\.\d*)?$/.test(typed)) return null;
    var n = Number(typed);
    return isFinite(n) ? n : null;
}

module.exports = { charge: charge, verdict: verdict, press: press, parse: parse, TABLE: TABLE };
