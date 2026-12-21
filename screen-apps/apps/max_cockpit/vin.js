'use strict';
/*
 * VIN facts any VIN carries (ISO 3779), our own code; Node 8.
 * decode(text) -> { ok, vin, short, year }: short = the last 7 (what E-Sys and dealers use), year = the model year from
 * the 10th character for cars from 2010 on (MAX Screen head units are from 2018 on). A head unit that gives only the short
 * VIN (7) is taken too: vin and short are then the same, no year (review 2026-12-07; the car check needs only the last 7).
 */
var VIN = /^[A-HJ-NPR-Z0-9]{17}$/;
var SHORT = /^[A-HJ-NPR-Z0-9]{7}$/;
var YEARS = 'ABCDEFGHJKLMNPRSTVWXY123456789';

function decode(value) {
    var vin = String(value === undefined || value === null ? '' : value).trim().toUpperCase();
    if (SHORT.test(vin)) return { ok: true, vin: vin, short: vin, year: null };
    if (!VIN.test(vin)) return { ok: false, vin: '', short: '', year: null };
    var i = YEARS.indexOf(vin.charAt(9));
    return { ok: true, vin: vin, short: vin.slice(10), year: i >= 0 ? 2010 + i : null };
}

module.exports = { decode: decode };
