'use strict';
/*
 * The converter's sums (our own code; Node 8): the unit pairs, a typed number in, the other unit out.
 * UNITS[i] = { a, b, toB(x), toA(y) }; format(n) gives a short, rounded number for the car's screen.
 */
var PSI_PER_BAR = 14.5037738;
var KM_PER_MI = 1.609344;
var US_MPG = 235.214583; // mpg (US) = 235.214583 / (L/100 km)
var UK_MPG = 282.480936; // mpg (UK) = 282.480936 / (L/100 km)
var LBFT_PER_NM = 0.737562149;
var HP_PER_KW = 1.34102209;
var L_PER_USGAL = 3.785411784;

function inverse(k) { return function (x) { return x === 0 ? NaN : k / x; }; }

var UNITS = [
    { a: 'bar', b: 'psi', toB: function (x) { return x * PSI_PER_BAR; }, toA: function (y) { return y / PSI_PER_BAR; } },
    { a: 'km', b: 'mi', toB: function (x) { return x / KM_PER_MI; }, toA: function (y) { return y * KM_PER_MI; } },
    { a: 'L/100 km', b: 'mpg (US)', toB: inverse(US_MPG), toA: inverse(US_MPG) },
    { a: 'L/100 km', b: 'mpg (UK)', toB: inverse(UK_MPG), toA: inverse(UK_MPG) },
    { a: 'Celsius', b: 'Fahrenheit', toB: function (x) { return x * 9 / 5 + 32; }, toA: function (y) { return (y - 32) * 5 / 9; } },
    { a: 'Nm', b: 'lb-ft', toB: function (x) { return x * LBFT_PER_NM; }, toA: function (y) { return y / LBFT_PER_NM; } },
    { a: 'kW', b: 'hp', toB: function (x) { return x * HP_PER_KW; }, toA: function (y) { return y / HP_PER_KW; } },
    { a: 'L', b: 'gal (US)', toB: function (x) { return x / L_PER_USGAL; }, toA: function (y) { return y * L_PER_USGAL; } },
];

/** A short number: 2 decimals under 100, 1 under 10000, none above; no trailing zeros. '-' when not a number. */
function format(n) {
    if (typeof n !== 'number' || !isFinite(n)) return '-';
    var abs = Math.abs(n);
    var digits = abs < 100 ? 2 : (abs < 10000 ? 1 : 0);
    var text = n.toFixed(digits);
    if (text.indexOf('.') >= 0) text = text.replace(/0+$/, '').replace(/\.$/, '');
    return text === '-0' ? '0' : text;
}

/** What was typed ("", "-", "2.", "2.45") as a number, or null when there is nothing to convert yet. */
function parse(typed) {
    if (!/^-?\d+(\.\d*)?$|^-?\.\d+$/.test(typed)) return null;
    var n = Number(typed);
    return isFinite(n) ? n : null;
}

/** One key on the typed text: '0'..'9', '.', 'sign', 'del', 'clear'. At most 7 digits. */
function press(typed, key) {
    if (key === 'clear') return '';
    if (key === 'del') return typed.slice(0, -1);
    if (key === 'sign') return typed.charAt(0) === '-' ? typed.slice(1) : '-' + typed;
    if (typed.replace(/[-.]/g, '').length >= 7) return typed;
    if (key === '.') return typed.indexOf('.') >= 0 ? typed : (typed === '' || typed === '-' ? typed + '0.' : typed + '.');
    if (/^\d$/.test(key)) return (typed === '0' ? '' : (typed === '-0' ? '-' : typed)) + key;
    return typed;
}

module.exports = { UNITS: UNITS, format: format, parse: parse, press: press };
