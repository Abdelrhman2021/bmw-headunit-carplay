// MAX Screen apps: the kit (tar, generator, runtime) and every app, run on the fake head unit.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import zlib from 'node:zlib';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { tgz, untgz } from '../kit/tar.mjs';
import { buildApp, checkSpec, LANGUAGES, LOCALES, packageFiles, readApp, screensFor, uuidFor } from '../kit/gen.mjs';
import { startApp, unpack } from '../kit/fake/head-unit.mjs';
import { FakeCar } from '../kit/fake/car.mjs';
import { createRequire } from 'node:module';
import * as acorn from 'acorn';

// Names newer than Node 8.16 (ES2018+ library or later Node globals). The parse below catches newer syntax:
// ?. ?? object spread, class fields, optional catch binding, for await, top-level await.
const NEWER_THAN_NODE8 = /^(globalThis|BigInt|structuredClone|queueMicrotask|AbortController|TextEncoder|TextDecoder|fromEntries|flat|flatMap|matchAll|trimStart|trimEnd|allSettled|replaceAll|finally)$/;

/** Fails unless the source is ES2017 script code (CommonJS) using only what Node 8.16 has. */
function node8Check(source, name) {
  try {
    acorn.parse(source, { ecmaVersion: 2017, sourceType: 'script' });
  } catch (e) {
    assert.fail(name + ' is not ES2017: ' + e.message);
  }
  let previous = null;
  for (const t of acorn.tokenizer(source, { ecmaVersion: 2017 })) {
    const before = previous;
    previous = t;
    // .finally is a keyword token; try { } finally { } is fine, promise.finally() is Node 10+
    const isName = t.type.label === 'name' || (t.value === 'finally' && before && before.type.label === '.');
    if (isName && NEWER_THAN_NODE8.test(t.value)) {
      assert.fail(name + ': ' + t.value + ' is newer than Node 8 (line ' + source.slice(0, t.start).split('\n').length + ')');
    }
  }
}

// Longest text a row keeps whole on the small 1280x480 screen, in characters (the HMI cuts longer one-line rows;
// labels wrap to 4 lines). Stricter than the picture check in kit/fake/preview.mjs, as BMW's rows may be narrower.
const FIT = { button: 34, info: 22, check: 30, label: 180, title: 28 };

test('every text fits its row on the smallest screen, in every language', () => {
  for (const id of fs.readdirSync(path.join(ROOT, 'apps'))) {
    const spec = JSON.parse(fs.readFileSync(path.join(ROOT, 'apps', id, 'app.json'), 'utf8'));
    const kind = {};
    for (const s of spec.screens) { kind[s.title] = 'title'; for (const it of s.items) kind[it.text] = it.kind; }
    for (const f of fs.readdirSync(path.join(ROOT, 'apps', id, 'texts'))) {
      const texts = JSON.parse(fs.readFileSync(path.join(ROOT, 'apps', id, 'texts', f), 'utf8'));
      for (const [key, value] of Object.entries(texts)) {
        const limit = FIT[kind[key]];
        if (limit) assert.ok([...value].length <= limit, `${id} ${f} ${key}: ${[...value].length} > ${limit} "${value}"`);
      }
    }
  }
});

test('node8Check: catches what Node 8 cannot run', () => {
  for (const bad of ['a?.b', 'a ?? b', 'var o = {...a}', 'class A { x = 1 }', 'try {} catch {}', '[1].flat()', 'Object.fromEntries([])', 'p.finally(f)', 'async function f(){ for await (const x of y) {} }']) {
    assert.throws(() => node8Check(bad, 'bad'), undefined, bad);
  }
  node8Check("'use strict'; async function f() { await g(); } var s = 'x'.padStart(3); Object.entries({});", 'ok');
});

const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const APPS = fs.readdirSync(path.join(ROOT, 'apps')).filter((d) => fs.existsSync(path.join(ROOT, 'apps', d, 'app.json')));
const out = fs.mkdtempSync(path.join(os.tmpdir(), 'emx-apps-'));
const built = Object.fromEntries(APPS.map((id) => [id, buildApp(path.join(ROOT, 'apps', id), out)]));
const pkgOf = (id) => unpack(path.join(out, built[id].artifact.name));
const VIN = 'WBA5R1C05LFH12345';
const require = createRequire(import.meta.url);

test('tar: same files give the same bytes, and they read back', () => {
  const files = [{ path: 'package/b.txt', bytes: Buffer.from('two') }, { path: 'package/a/one.json', bytes: Buffer.from('{}') }];
  const a = tgz(files), b = tgz([...files].reverse());
  assert.deepEqual(a, b);
  const back = untgz(a);
  assert.deepEqual(back.map((f) => f.path), ['package/a/one.json', 'package/b.txt']);
  assert.equal(back[1].bytes.toString(), 'two');
  assert.throws(() => tgz([{ path: '../x', bytes: Buffer.alloc(1) }]), /bad path/);
});

test('every app builds the same bytes twice', () => {
  for (const id of APPS) {
    const again = buildApp(path.join(ROOT, 'apps', id), fs.mkdtempSync(path.join(os.tmpdir(), 'emx-again-')));
    assert.equal(again.artifact.sha256, built[id].artifact.sha256, id);
    assert.equal(again.artifact.size, built[id].artifact.size, id);
  }
});

test('the generator refuses a bad app.json and missing texts', () => {
  const app = readApp(path.join(ROOT, 'apps', 'max_cockpit'));
  assert.deepEqual(checkSpec(app.spec, app.texts), []);
  const bad = checkSpec({ ...app.spec, id: 'Bad-Id', version: '1', screens: [{ name: 'A', title: 'TITLE', items: [{ name: 'A', kind: 'slider' }] }] }, app.texts);
  assert.ok(bad.some((p) => /id must/.test(p)) && bad.some((p) => /version/.test(p)) && bad.some((p) => /twice/.test(p)) && bad.some((p) => /kind/.test(p)));
  const texts = { ...app.texts, de: { ...app.texts.de } };
  delete texts.de.MENU_CAR;
  assert.ok(checkSpec(app.spec, texts).some((p) => /de: text MENU_CAR missing/.test(p)));
});

for (const id of APPS) {
  test(id + ': package is what the car installs, with no BMW code in it', () => {
    const files = packageFiles(readApp(path.join(ROOT, 'apps', id)));
    const paths = files.map((f) => f.path);
    for (const need of ['package/package.json', 'package/manifest.json', 'package/permissions.json', 'package/config/base.json',
      'package/rhmiData/application.json', 'package/rhmiData/uiDescriptions/ID7/application.xml', 'package/rhmiData/uiDescriptions/ID8/uiDescription.json',
      'package/javascript/app.js', 'package/javascript/screen.js']) assert.ok(paths.includes(need), need);
    assert.ok(!paths.some((p) => p.includes('node_modules')), 'never ships an oap-sdk');
    const pkg = JSON.parse(files.find((f) => f.path === 'package/package.json').bytes);
    assert.equal(pkg.name, id);
    assert.equal(pkg.main, 'javascript/app.js');
    assert.equal(built[id].artifact.name, id + '@' + pkg.version + '.tgz');
    // every head-unit language has a texts file holding every StringId the screens use
    const app = JSON.parse(files.find((f) => f.path === 'package/rhmiData/application.json').bytes);
    for (const locale of Object.keys(LOCALES)) {
      const texts = JSON.parse(files.find((f) => f.path.endsWith('/texts/' + locale + '.json')).bytes);
      assert.ok(texts[app.application.entryPoints[0].textId], locale + ' tile text');
      for (const h of ['ID7', 'ID8']) {
        const ui = JSON.parse(files.find((f) => f.path === `package/rhmiData/uiDescriptions/${h}/uiDescription.json`).bytes);
        for (const c of Object.values(ui.containers)) for (const comp of Object.values(c.components)) {
          for (const cell of Object.values(comp.rows[0])) if (cell.type === 'StringId') assert.ok(texts[cell.value], locale + ' ' + cell.value);
        }
      }
    }
    // the icon is a 140x140 PNG
    const icon = files.find((f) => f.path.endsWith('_icon.png')).bytes;
    assert.equal(icon.subarray(1, 4).toString(), 'PNG');
    assert.equal(icon.readUInt32BE(16), 140);
    // javascript the car's Node 8.16 runs: a real ES2017 parse and no library calls Node 8 lacks
    for (const f of files.filter((x) => x.path.endsWith('.js'))) node8Check(f.bytes.toString(), f.path);
  });

  test(id + ': iDrive 7 and iDrive 8 screens keep the same states and items', () => {
    const app = readApp(path.join(ROOT, 'apps', id));
    const a = screensFor(app.spec, 'ID7'), b = screensFor(app.spec, 'ID8');
    assert.deepEqual(Object.keys(a.ui.containers), Object.keys(b.ui.containers));
    for (const sid of Object.keys(a.ui.containers)) {
      const names = (u) => Object.values(u.ui.containers[sid].components).map((c) => c.name).filter((n) => n !== 'EMX_HMI_ID8');
      assert.deepEqual(names(a), names(b));
    }
    // ids are unique within one description
    const ids = [...a.xml.matchAll(/ id="(\d+)"/g)].map((m) => m[1]).filter((v, i, all) => all.indexOf(v) !== i);
    assert.equal(a.xml.match(/<container id="(\d+)"/g).length, app.spec.screens.length);
    assert.ok(ids.every((v) => Number(v) <= 3), 'only property ids repeat');
  });
}

test('uuids are stable and differ per app', () => {
  assert.equal(uuidFor('max_cockpit', 'entry'), uuidFor('max_cockpit', 'entry'));
  assert.notEqual(uuidFor('max_cockpit', 'entry'), uuidFor('other_app', 'entry'));
  assert.match(uuidFor('x'), /^[0-9a-f]{8}-[0-9a-f]{4}-5[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
});

const CAR = 'max_cockpit';
const DIR = path.join(ROOT, 'apps', CAR);
const noErrors = (hu) => assert.ok(!hu.logs.some(([level]) => level === 'error'), JSON.stringify(hu.logs));
const item = (hu, name) => hu.screen().items.find((i) => i.name === name);

/** The app package as the car gets it. */
function carPkg() {
  return pkgOf(CAR);
}

const until = async (check, ms = 2000) => { const end = Date.now() + ms; while (!check() && Date.now() < end) await new Promise((r) => setTimeout(r, 10)); };
const sectionsShown = (hu) => ['goScan', 'goAmbient', 'goCodings', 'goBattery', 'goChecklist', 'goConvert'].filter((n) => item(hu, n));

/** The app on the fake car (no server, no internet: hu.asked must stay empty); waits for its start. */
async function startCar(opts = {}, dir = carPkg()) {
  const hu = await startApp(dir, { hmi: 'ID7', vin: VIN, server: null, ...opts });
  await new Promise((r) => setTimeout(r, 60));
  return hu;
}

/** Starts the one app, taps its tile and opens a section from the menu. */
async function openSection(button, opts) {
  const hu = await startCar(opts);
  await hu.tapTile();
  assert.equal(hu.open, 'MAIN');
  await hu.press(button);
  return hu;
}

test('one app: MAX Cockpit', () => {
  assert.deepEqual(APPS, [CAR]);
});

test('MAX Cockpit: the tile opens the menu, every page opens and goes back, nothing crashes (iDrive 7, English)', async () => {
  const hu = await startCar({ hmi: 'ID7', vin: VIN });
  assert.ok(hu.active, 'reported active');
  await hu.tapTile();
  assert.equal(hu.open, 'MAIN');
  assert.deepEqual(hu.screen().items.filter((i) => i.button).map((i) => i.text),
    ['This car', 'Car faults', 'Ambient light', 'Coding list', 'Battery check', 'Coding checklist', 'Converter', 'About']);
  await hu.press('goCar');
  const car = Object.fromEntries(hu.screen().items.map((i) => [i.name, i.value]));
  assert.equal(car.carVin, VIN);
  assert.equal(car.carShort, 'FH12345');
  assert.equal(car.carYear, '2020');
  assert.equal(car.carScreen, 'iDrive 7');
  await hu.back();
  for (const [button, screen] of [['goScan', 'S_MAIN'], ['goCodings', 'L_MAIN'], ['goBattery', 'B_MAIN'], ['goChecklist', 'K_MAIN'], ['goConvert', 'U_MAIN']]) {
    await hu.press(button);
    assert.equal(hu.open, screen, button);
    await hu.back();
    assert.equal(hu.open, 'MAIN', 'back from ' + screen);
  }
  await hu.press('goAbout');
  const about = Object.fromEntries(hu.screen().items.map((i) => [i.name, i.value]));
  assert.equal(about.aboutVersion, built[CAR].version);
  assert.equal(about.aboutSite, 'github.com/kdrcoding/bmw-headunit-carplay');
  assert.deepEqual(hu.asked, [], 'it never goes to the internet');
  noErrors(hu);
});

test('MAX Cockpit on iDrive 8 in German: its cells, its texts', async () => {
  const hu = await startCar({ hmi: 'ID8', locale: 'de_DE', vin: VIN, vinStyle: 'callback' });
  await hu.tapTile();
  assert.equal(item(hu, 'goCar').text, 'Dieses Auto');
  await hu.press('goCar');
  const car = Object.fromEntries(hu.screen().items.map((i) => [i.name, i]));
  assert.equal(car.carScreen.value, 'iDrive 8');
  assert.equal(car.carVin.text, 'FIN');
  assert.equal(car.carVin.value, VIN);
  assert.ok(hu.calls.some((c) => c[0] === 'setValue' && c[3] === 'FrequencyText'), 'iDrive 8 rows use FrequencyText');
});

test('MAX Cockpit: no VIN, a VIN as a plain value, a bad VIN or no getVin: dashes, never a crash', async () => {
  for (const opts of [{ vin: null }, { vin: VIN, vinStyle: 'value' }, { vin: 'NOT A VIN' }, { vinStyle: 'none' }]) {
    const hu = await startCar({ hmi: 'ID7', vin: undefined, ...opts });
    await hu.tapTile();
    await hu.press('goCar');
    assert.equal(item(hu, 'carVin').value, opts.vinStyle === 'value' ? VIN : '-', JSON.stringify(opts));
  }
});

test('the runtime never crashes: no screens, or an HMI that refuses every write', async () => {
  const idle = await startApp(pkgOf(CAR), { hmi: 'ID7', vin: VIN, noScreens: true });
  assert.ok(idle.active);
  assert.ok(idle.logs.some(([level, t]) => level === 'error' && /no RHMI application/.test(t)));
  const refused = await startApp(pkgOf(CAR), { hmi: 'ID7', vin: VIN, fail: { setValue: true } });
  await refused.tapTile();
  assert.equal(refused.open, 'MAIN');
  assert.ok(refused.logs.some(([level, t]) => level === 'warn' && /fake HMI refused/.test(t)));
});

test('the runtime only sends plain ASCII text and cuts long text', () => {
  const { ascii, MAX_TEXT } = require('../kit/runtime/screen.js');
  assert.equal(ascii('Größe'), 'Gr??e');
  assert.equal(ascii(null), '');
  assert.equal(ascii('x'.repeat(500)).length, MAX_TEXT);
});

test('VIN facts: short VIN and model year', () => {
  const { decode } = require('../apps/max_cockpit/vin.js');
  assert.deepEqual(decode(' wba5r1c05lfh12345 '), { ok: true, vin: VIN, short: 'FH12345', year: 2020 });
  assert.equal(decode('WBA5R1C05SFH12345').year, 2025);
  assert.equal(decode('WBA5R1C05IFH12345').ok, false, 'I is never in a VIN');
  assert.equal(decode('').ok, false);
});

test('every app text exists in our 10 languages', () => {
  for (const id of APPS) {
    const app = readApp(path.join(ROOT, 'apps', id));
    for (const lang of LANGUAGES) assert.deepEqual(Object.keys(app.texts[lang]).sort(), Object.keys(app.texts.en).sort(), id + ' ' + lang);
  }
});

test('catalog entry: name, size and sha256 match the package file', () => {
  for (const id of APPS) {
    const e = built[id];
    const bytes = fs.readFileSync(path.join(out, e.artifact.name));
    assert.equal(e.artifact.size, bytes.length);
    assert.equal(e.artifact.sha256, crypto.createHash('sha256').update(bytes).digest('hex'));
    assert.equal(e.kind, 'app');
    assert.ok(e.title && e.texts.de.title);
  }
});

// Safe by design: the package can read the VIN and its own files, nothing more. No network, no child processes,
// no file writes, no eval. The car is reached only through carlink.js (the head unit's diagnostic service), which lets
// only reads and the timed ambient colour through (its allowed() is tested on its own). A new section that breaks this fails here.
test('security: no network, no writes, no eval; the car only through carlink.js', () => {
  const files = packageFiles(readApp(DIR));
  const js = files.filter((f) => f.path.endsWith('.js'));
  assert.ok(js.length >= 10, 'every section is packaged');
  const FORBIDDEN = [
    /require\(\s*['"](https?|http2|net|tls|dgram|dns|child_process|cluster|worker_threads|vm|inspector|os)['"]\s*\)/,
    /\b(writeFile|writeFileSync|appendFile|appendFileSync|createWriteStream|unlink|unlinkSync|rmdir|rmSync|mkdir|mkdirSync|rename|renameSync|chmod|copyFile)\b/,
    /\beval\s*\(/, /\bnew\s+Function\b/, /\bprocess\.(env|binding|dlopen)\b/,
    /\bfetch\s*\(/, /XMLHttpRequest|WebSocket/,
  ];
  for (const f of js) {
    const src = f.bytes.toString();
    for (const re of FORBIDDEN) assert.doesNotMatch(src, re, f.path);
    // no server, no licence: nothing in the package names an address or a code check
    assert.doesNotMatch(src, /esysmax\.com|licence|unlock|nonce|BEGIN PUBLIC KEY/i, f.path);
    // modules it may load: its own files, the platform's sdk, fs/path/zlib to read its own data
    const isLink = f.path === 'package/javascript/carlink.js';
    const allowed = ['oap-sdk', 'fs', 'path', 'zlib'].concat(isLink ? ['someip'] : []);
    if (isLink) {
      assert.deepEqual([...new Set([...src.matchAll(/callMethod\(\s*'(\w+)'/g)].map((m) => m[1]))], ['sendTasuRequest'], 'one car call: the diagnostic request');
      assert.match(src, /if \(!allowed\(target, sid, data\)\)/, 'every request passes allowed()');
    }
    for (const m of src.matchAll(/require\(\s*['"]([^'"]+)['"]\s*\)/g)) {
      assert.ok(/^\.\//.test(m[1]) || allowed.includes(m[1]), f.path + ' loads ' + m[1]);
    }
    // the only car data it asks for is the VIN
    for (const m of src.matchAll(/\bsdk\.(\w+)/g)) {
      assert.ok(['getVin', 'OnlineApp', 'logging'].includes(m[1]), f.path + ' uses sdk.' + m[1]);
    }
  }
  const perms = JSON.parse(files.find((f) => f.path === 'package/permissions.json').bytes);
  // it asks the platform only for what every app needs to start and show its tile: no car data services
  const asked = [...perms.masterAccessTable, ...perms.masterRegistrationTable].map((e) => e.interfaceName.split('/').pop()).sort();
  assert.deepEqual(asked, ['AppStart', 'AppStatus', 'HeartbeatMonitor', 'OAPController', 'PrivateEntryPoint']);
  for (const t of ['mediatorAccessTable', 'ownerAccessTable', 'mediatorRegistrationTable', 'ownerRegistrationTable', 'domainRoleTable']) assert.deepEqual(perms[t], [], t);
});

test('MAX Cockpit: a section that fails to load hides its button; the rest keeps working', async () => {
  const pkg = carPkg();
  fs.writeFileSync(path.join(pkg, 'javascript', 'section-battery.js'), 'throw new Error("broken section");');
  const hu = await startCar({}, pkg);
  await hu.tapTile();
  assert.ok(!item(hu, 'goBattery'), 'broken section is hidden');
  assert.ok(item(hu, 'goScan'), 'other sections stay');
  await hu.press('goChecklist');
  assert.equal(hu.open, 'K_MAIN');
});



test('Coding list: pick a model, see its changes, open one; iDrive 7 and 8', async () => {
  const data = JSON.parse(fs.readFileSync(path.join(DIR, 'data', 'codings.json'), 'utf8'));
  for (const hmi of ['ID7', 'ID8']) {
    const hu = await openSection('goCodings', { hmi, locale: hmi === 'ID7' ? 'en_GB' : 'de_DE' });
    assert.equal(hu.open, 'L_MAIN');
    const buttons = hu.screen().items.filter((i) => i.button);
    assert.deepEqual(buttons.map((b) => b.text), data.models.map((m) => m.name), hmi + ' one button per model, in order');
    await hu.press('L_model1');
    assert.equal(hu.open, 'L_LIST');
    assert.equal(item(hu, 'L_listModel').value, data.models[0].name);
    assert.deepEqual(hu.screen().items.filter((i) => i.button).map((b) => b.text), data.models[0].changes.map((c) => c.name));
    await hu.press('L_change1');
    assert.equal(hu.open, 'L_CHANGE');
    const ch = Object.fromEntries(hu.screen().items.map((i) => [i.name, i]));
    assert.equal(ch.L_chName.text, data.models[0].changes[0].name);
    assert.equal(ch.L_chModule.value, data.models[0].changes[0].module);
    assert.equal(!!ch.L_chNote, !!data.models[0].changes[0].note);
    await hu.back();
    await hu.back();
    const small = data.models.reduce((a, b, i) => (b.changes.length < data.models[a].changes.length ? i : a), 0);
    await hu.press('L_model' + (small + 1));
    assert.equal(hu.screen().items.filter((i) => i.button).length, data.models[small].changes.length);
    noErrors(hu);
  }
});

test('Coding list: the list fits the screens and is plain ASCII', () => {
  const data = JSON.parse(fs.readFileSync(path.join(DIR, 'data', 'codings.json'), 'utf8'));
  assert.ok(data.models.length >= 1 && data.models.length <= 12, 'at most 12 model rows');
  const ids = new Set();
  for (const m of data.models) {
    assert.ok(!ids.has(m.id), 'model twice: ' + m.id);
    ids.add(m.id);
    assert.ok(m.name.length <= 34, m.name);
    assert.ok(m.changes.length >= 1 && m.changes.length <= 17, m.id + ': at most 17 change rows');
    for (const c of m.changes) {
      assert.ok(c.name.length <= 48, m.id + ': ' + c.name);
      assert.ok(c.module.length <= 22, m.id + ': module ' + c.module); // the narrow 30% value column on iDrive 7
      assert.ok(c.note.length <= 180, m.id + ': note ' + c.note);
      assert.doesNotMatch(c.name + c.module + c.note, /[^\x20-\x7e]/, 'ASCII only');
    }
  }
});

test('Converter: the sums are right, typing is forgiving', () => {
  const conv = require('../apps/max_cockpit/convert.js');
  const near = (a, b, tol = 0.01) => assert.ok(Math.abs(a - b) <= tol, a + ' vs ' + b);
  const unit = (a, b) => conv.UNITS.find((u) => u.a === a && u.b === b);
  near(unit('bar', 'psi').toB(2.4), 34.81);
  near(unit('bar', 'psi').toA(36), 2.482);
  near(unit('km', 'mi').toB(100), 62.137);
  near(unit('L/100 km', 'mpg (US)').toB(8), 29.40);
  near(unit('L/100 km', 'mpg (UK)').toB(8), 35.31);
  near(unit('L/100 km', 'mpg (US)').toA(30), 7.84);
  near(unit('Celsius', 'Fahrenheit').toB(-40), -40);
  near(unit('Celsius', 'Fahrenheit').toA(212), 100);
  near(unit('Nm', 'lb-ft').toB(500), 368.78);
  near(unit('kW', 'hp').toB(250), 335.26);
  near(unit('L', 'gal (US)').toB(60), 15.85);
  for (const u of conv.UNITS) near(u.toA(u.toB(12.5)), 12.5, 1e-9);
  assert.equal(conv.format(34.8095), '34.81');
  assert.equal(conv.format(368.78), '368.8');
  assert.equal(conv.format(2.5), '2.5');
  assert.equal(conv.format(12000.4), '12000');
  assert.equal(conv.format(-0.001), '0');
  assert.equal(conv.format(NaN), '-');
  assert.equal(conv.format(Infinity), '-');
  let t = '';
  for (const k of ['0', '0', '2', '.', '.', '4', '5']) t = conv.press(t, k);
  assert.equal(t, '2.45');
  assert.equal(conv.press('', '.'), '0.');
  assert.equal(conv.press('12', 'sign'), '-12');
  assert.equal(conv.press('-12', 'sign'), '12');
  assert.equal(conv.press('1234567', '8'), '1234567', 'at most 7 digits');
  assert.equal(conv.press('2.45', 'del'), '2.4');
  assert.equal(conv.press('2.45', 'clear'), '');
  assert.equal(conv.parse(''), null);
  assert.equal(conv.parse('-'), null);
  assert.equal(conv.parse('2.'), 2);
  assert.equal(conv.parse('-0.5'), -0.5);
});

test('Converter: pick, type, see the result live, swap; iDrive 7 and 8', async () => {
  for (const hmi of ['ID7', 'ID8']) {
    const hu = await openSection('goConvert', { hmi, locale: hmi === 'ID7' ? 'en_GB' : 'ja_JP' });
    assert.equal(hu.open, 'U_MAIN');
    await hu.press('U_conv1');
    assert.equal(hu.open, 'U_CONVERT');
    const row = (name) => item(hu, 'U_' + name);
    assert.equal(row('rowFrom').text, 'bar');
    assert.equal(row('rowTo').text, 'psi');
    assert.equal(row('rowTo').value, '-');
    for (const k of ['2', 'Dot', '4']) await hu.press('U_key' + k);
    assert.equal(row('rowFrom').value, '2.4');
    assert.equal(row('rowTo').value, '34.81');
    await hu.press('U_keySwap');
    assert.equal(row('rowFrom').text, 'psi');
    assert.equal(row('rowFrom').value, '34.81');
    assert.equal(row('rowTo').value, '2.4');
    await hu.press('U_keyClear');
    assert.equal(row('rowFrom').value, '-');
    await hu.back();
    await hu.press('U_conv5');
    for (const k of ['Sign', '4', '0']) await hu.press('U_key' + k);
    assert.equal(row('rowFrom').text, 'Celsius');
    assert.equal(row('rowTo').value, '-40');
    await hu.press('U_keyDel');
    assert.equal(row('rowTo').value, '24.8');
    noErrors(hu);
  }
});

test('Coding checklist: tick steps, see the count, ready at the end, start again; iDrive 7 and 8', async () => {
  for (const hmi of ['ID7', 'ID8']) {
    const hu = await openSection('goChecklist', { hmi, locale: hmi === 'ID7' ? 'en_GB' : 'ru_RU' });
    assert.equal(hu.open, 'K_MAIN');
    const row = (name) => item(hu, 'K_' + name);
    assert.equal(row('progress').value, '0 / 8');
    assert.ok(!row('ready'), 'ready is hidden at first');
    await hu.press('K_step2');
    assert.equal(row('step2').value, 'OK');
    assert.equal(row('progress').value, '1 / 8');
    await hu.press('K_step2');
    assert.equal(row('step2').value, '', 'a second tap unticks');
    for (let s = 1; s <= 8; s++) await hu.press('K_step' + s);
    assert.equal(row('progress').value, '8 / 8');
    assert.ok(row('ready'), 'ready shows when every step is done');
    await hu.press('K_restart');
    assert.equal(row('progress').value, '0 / 8');
    assert.ok(!row('ready'));
    assert.ok(hu.screen().items.filter((i) => i.name.startsWith('K_step')).every((i) => i.value === '' && i.button));
    noErrors(hu);
  }
});

test('Battery check: charge and verdict are right, typing is forgiving', () => {
  const b = require('../apps/max_cockpit/battery.js');
  assert.equal(b.charge(12.73), 100);
  assert.equal(b.charge(13.1), 100);
  assert.equal(b.charge(12.1), 50);
  assert.equal(b.charge(12.44), 75);
  assert.equal(b.charge(11.0), 0);
  for (let v = 11.3; v < 12.8; v += 0.05) assert.ok(b.charge(v + 0.05) >= b.charge(v), 'rises with the voltage');
  assert.equal(b.verdict(null, false), 'type');
  assert.equal(b.verdict(1.2, false), 'odd');
  assert.equal(b.verdict(24.5, true), 'odd');
  assert.equal(b.verdict(12.6, false), 'good');
  assert.equal(b.verdict(12.2, false), 'low');
  assert.equal(b.verdict(11.8, false), 'flat');
  assert.equal(b.verdict(13.6, true), 'chGood');
  assert.equal(b.verdict(12.8, true), 'chLow');
  assert.equal(b.verdict(15.2, true), 'chHigh');
  let t = '';
  for (const k of ['1', '2', '4', '5']) t = b.press(t, k);
  assert.equal(t, '12.45', 'the point comes by itself after two digits');
  assert.equal(b.press('12.45', '6'), '12.45', 'at most 5 characters');
  assert.equal(b.press('', '.'), '0.');
  assert.equal(b.press('9', '.'), '9.');
  assert.equal(b.press('12.4', 'del'), '12.');
  assert.equal(b.parse('12.'), 12);
  assert.equal(b.parse(''), null);
});

test('Battery check: type, see charge and verdict, tick the charger; iDrive 7 and 8', async () => {
  for (const hmi of ['ID7', 'ID8']) {
    const hu = await openSection('goBattery', { hmi, locale: hmi === 'ID7' ? 'en_GB' : 'tr_TR' });
    assert.equal(hu.open, 'B_MAIN');
    const row = (name) => item(hu, 'B_' + name);
    const says = () => hu.screen().items.filter((i) => i.name.startsWith('B_say_')).map((i) => i.name);
    assert.deepEqual(says(), ['B_say_type']);
    for (const k of ['1', '2', '6']) await hu.press('B_key' + k);
    assert.equal(row('rowVolts').value, '12.6 V');
    assert.equal(row('rowCharge').value, '90 %');
    assert.deepEqual(says(), ['B_say_good']);
    await hu.press('B_keyClear');
    for (const k of ['1', '1', '8']) await hu.press('B_key' + k);
    assert.deepEqual(says(), ['B_say_flat']);
    await hu.press('B_chargerOn');
    assert.equal(row('chargerOn').value, 'OK');
    assert.ok(!row('rowCharge'), 'no charge figure while charging');
    assert.deepEqual(says(), ['B_say_chLow']);
    await hu.press('B_keyClear');
    for (const k of ['1', '3', '8']) await hu.press('B_key' + k);
    assert.deepEqual(says(), ['B_say_chGood']);
    noErrors(hu);
  }
});














// ------------------------------------------------------------------------------------------ review 2026-12-07 (car app)







// ---- the car link: Car faults and Ambient light on the fake car (kit/fake/car.mjs) ----

const udsSent = (hu) => hu.calls.filter((c) => c[0] === 'uds').map((c) => [c[1], c[2], c[3]]);

test('Car faults: reads every unit once (19 02), shows each fault with its unit and code; nothing is written', async () => {
  const car = new FakeCar();
  const hu = await openSection('goScan', { car });
  assert.equal(hu.open, 'S_MAIN');
  assert.ok(item(hu, 'S_say_idle'));
  await hu.press('S_read');
  await until(() => item(hu, 'S_say_found') || item(hu, 'S_say_error') || item(hu, 'S_say_noLink'), 15000);
  assert.ok(item(hu, 'S_say_found'), 'faults found');
  assert.deepEqual(udsSent(hu), [[0xDF, 0x19, [0x02, 0x0C]]], 'one request to every unit, a read');
  assert.equal(item(hu, 'S_count').value, '4');
  const rows = hu.screen().items.filter((i) => /^S_row\d+$/.test(i.name));
  assert.deepEqual(rows.map((r) => r.text), ['DME  80 1C 20', 'DME  48 01 30', 'BDC  A7 10 55']);
  assert.equal(rows[0].value, '-', 'no fault texts ship in the open app: the code and its unit show');
  assert.ok(!item(hu, 'S_more'));
  assert.deepEqual(car.writes, []);
  noErrors(hu);
});

test('Car faults: a clean car says so; more than 12 faults show +N', async () => {
  const clean = new FakeCar({ units: { 0x12: { faults: [] }, 0x60: { faults: [] } }, lights: [[], []] });
  let hu = await openSection('goScan', { car: clean });
  await hu.press('S_read');
  await until(() => item(hu, 'S_say_none'), 15000);
  assert.ok(item(hu, 'S_say_none'));
  const many = { units: { 0x12: { faults: Array.from({ length: 15 }, (_, i) => [0x80, 0x00, i + 1, 0x08]) } }, lights: [[], []] };
  hu = await openSection('goScan', { car: new FakeCar(many) });
  await hu.press('S_read');
  await until(() => item(hu, 'S_say_found'), 15000);
  assert.equal(hu.screen().items.filter((i) => /^S_row\d+$/.test(i.name)).length, 12);
  assert.equal(item(hu, 'S_more').value, '+3');
});

test('Car faults and Ambient light without a car link: one plain line, nothing sent, no crash', async () => {
  let hu = await openSection('goScan', {});
  await hu.press('S_read');
  await until(() => item(hu, 'S_say_noLink'), 5000);
  assert.ok(item(hu, 'S_say_noLink'));
  hu = await openSection('goAmbient', {});
  await hu.press('A_c_blue');
  await until(() => item(hu, 'A_say_noLink'), 5000);
  assert.ok(item(hu, 'A_say_noLink'));
  noErrors(hu);
});

test('Ambient light: a colour goes to both light buses with its brightness and a 240 s time; car colour gives them back', async () => {
  const car = new FakeCar();
  const hu = await openSection('goAmbient', { car });
  assert.equal(hu.open, 'A_MAIN');
  await hu.press('A_b50');
  assert.deepEqual(car.writes, [], 'no colour picked yet: nothing sent');
  await hu.press('A_c_blue');
  await until(() => item(hu, 'A_say_on'), 5000);
  assert.ok(item(hu, 'A_say_on'));
  assert.deepEqual(car.writes, [
    { bus: 0, nad: 0, on: 1, bright: 50, rgb: [0x00, 0x30, 0xFE], seconds: 240 },
    { bus: 1, nad: 0, on: 1, bright: 50, rgb: [0x00, 0x30, 0xFE], seconds: 240 },
  ]);
  assert.equal(item(hu, 'A_rowBright').value, '50 %');
  await hu.press('A_carColour');
  await until(() => item(hu, 'A_say_back'), 5000);
  assert.deepEqual(car.writes.slice(2), [
    { bus: 0, nad: 0, on: 0, bright: 0, rgb: [0, 0, 0], seconds: 0 },
    { bus: 1, nad: 0, on: 0, bright: 0, rgb: [0, 0, 0], seconds: 0 },
  ]);
  assert.ok(udsSent(hu).every(([t, sid]) => t === 0x40 && sid === 0x2E), 'only the body module, only the light write');
  noErrors(hu);
});

test('Ambient light: a car without the light module says it did not take it', async () => {
  const hu = await openSection('goAmbient', { car: new FakeCar({ units: { 0x12: { faults: [] } }, lights: [[], []] }) });
  await hu.press('A_c_red');
  await until(() => item(hu, 'A_say_error'), 15000);
  assert.ok(item(hu, 'A_say_error'));
});

test('sleep guard: a car locked and left for over 60 s gets nothing', async () => {
  const realNow = Date.now;
  try {
    const car = new FakeCar();
    const hu = await openSection('goAmbient', { car, carState: 'PARKEN_BN_IO', power: 'SLEEPDELAY_MODE_USER_OFF' });
    // the first minute after the car is left still works (someone just got out), then nothing goes out
    await hu.press('A_c_red');
    await until(() => item(hu, 'A_say_on'), 5000);
    assert.equal(udsSent(hu).length, 2);
    Date.now = () => realNow() + 61000;
    await hu.press('A_c_green');
    await until(() => item(hu, 'A_say_asleep'), 5000);
    assert.ok(item(hu, 'A_say_asleep'));
    assert.equal(udsSent(hu).length, 2, 'nothing more sent');
  } finally { Date.now = realNow; }
});

test('car link: a head unit not ready at the first tap gets the link made again, no app restart', async () => {
  const realNow = Date.now;
  const car = new FakeCar();
  const hu = await openSection('goScan', { car });
  const file = path.join(hu.hu.dir, 'someipInterfaces', 'com_harman_infotainment_systemfunctions_tasu_tasu_InternalTasu.json');
  const kept = fs.readFileSync(file);
  try {
    fs.rmSync(file);
    await hu.press('S_read');
    await until(() => item(hu, 'S_say_noLink'), 5000);
    assert.ok(item(hu, 'S_say_noLink'), 'not ready: no link');
    fs.writeFileSync(file, kept);
    Date.now = () => realNow() + 6000;
    await hu.press('S_read');
    await until(() => item(hu, 'S_say_found'), 15000);
    assert.ok(item(hu, 'S_say_found'), 'ready now: the scan works');
  } finally { Date.now = realNow; if (!fs.existsSync(file)) fs.writeFileSync(file, kept); }
});

test('car link: only reads and the light colour may go out', () => {
  const amb = require('../apps/max_cockpit/section-ambient.js');
  const { allowed: ok } = require('../apps/max_cockpit/carlink.js');
  for (const bus of [0, 1]) {
    for (const name of Object.keys(amb.COLOURS)) for (const b of [25, 50, 75, 100]) assert.ok(ok(0x40, 0x2E, amb.request(bus, amb.COLOURS[name], b)), name + ' ' + b);
    assert.ok(ok(0x40, 0x2E, amb.request(bus, null)), 'back to the car');
  }
  const { allowed } = require('../apps/max_cockpit/carlink.js');
  assert.ok(allowed(0xDF, 0x19, [0x02, 0x0C]));
  assert.ok(allowed(0x40, 0x22, [0xDA, 0x5F]));
  assert.ok(allowed(0x40, 0x2E, [0xDA, 0x5E, 0, 1, 50, 1, 2, 3, 240]));
  assert.ok(allowed(0x40, 0x2E, [0xE3, 0xD1, 0, 0, 0, 0, 0, 0, 0]));
  for (const [t, sid, d] of [
    [0xDF, 0x14, [0xFF, 0xFF, 0xFF]],          // clear faults
    [0x12, 0x2E, [0xDA, 0x5E, 0, 1, 50, 1, 2, 3, 240]], // a write to another unit
    [0x40, 0x2E, [0xDA, 0x5E, 0, 1]],          // a short write
    [0x40, 0x2E, [0x37, 0xFE, 1]],             // any other write on the body module
    [0x40, 0x31, [0x01, 0x0F, 0x06]],          // routines
    [0x40, 0x11, [0x01]],                      // reset
    [0x40, 0x10, [0x02]],                      // sessions
    [0x40, 0x27, [0x01]],                      // security access
    [0x40, 0x34, [0x00]], [0x40, 0x36, [0x01]], [0x40, 0x3D, [0x00]], [0x40, 0x85, [0x02]], [0x40, 0x28, [0x03]],
    [0xDF, 0x22, [0xF1, 0x90]],                // reads go to one unit only
    [0x40, 0x22, [0xF1]],                      // half an identifier
    [0x40, 0x22, [0xF1, 0x90, 300]],           // not a byte
    [0x40, 0x2E, [0xDA, 0x5E, 5, 1, 50, 1, 2, 3, 240]],   // one light only: never (address 0 = all)
    [0x40, 0x2E, [0xDA, 0x5E, 0, 1, 50, 1, 2, 3, 0]],     // on with no time: the car would never take it back
    [0x40, 0x2E, [0xDA, 0x5E, 0, 1, 50, 1, 2, 3, 241]],   // longer than 4 minutes
    [0x40, 0x2E, [0xDA, 0x5E, 0, 1, 101, 1, 2, 3, 240]],  // brightness over 100
    [0x40, 0x2E, [0xDA, 0x5E, 0, 1, 50, 0xFF, 2, 3, 240]], // FF is "no change", never sent
    [0x40, 0x2E, [0xDA, 0x5E, 0, 2, 50, 1, 2, 3, 240]],   // on is 0 or 1
    [0x40, 0x2E, [0xDA, 0x5E, 0, 0, 50, 0, 0, 0, 0]],     // off is all 0
  ]) assert.equal(allowed(t, sid, d), false, sid.toString(16) + ' ' + d.join(','));
});

test('built/ (the copy NBT CarPlay puts on the USB stick) is exactly what the sources build: npm run payload after a change', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'emx-payload-'));
  const here = path.dirname(fileURLToPath(import.meta.url));
  const entry = buildApp(path.join(here, '..', 'apps', 'max_cockpit'), tmp);
  const built = path.join(here, '..', 'built');
  const names = fs.readdirSync(tmp).sort();
  assert.deepEqual(fs.readdirSync(built).sort(), names, 'built/ holds only the current version');
  for (const n of names) assert.ok(fs.readFileSync(path.join(built, n)).equals(fs.readFileSync(path.join(tmp, n))), n + ' is stale');
  assert.equal(entry.artifact.size, fs.statSync(path.join(built, entry.artifact.name)).size);
  fs.rmSync(tmp, { recursive: true, force: true });
});
