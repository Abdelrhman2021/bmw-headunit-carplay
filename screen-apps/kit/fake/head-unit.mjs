// Fake head unit for MAX Screen apps (our own code). It unpacks a built app package, gives its javascript a stand-in
// oap-sdk (OnlineApp, getVin, logging) that acts like the platform as the apps use it, and keeps the screens the app's
// rhmiData describes: which state is open, every item's text and visibility. Tests and the fake screen drive it:
// tap the tile, press buttons, go back, read the screen as text in any head-unit language.
//
// It proves our package, our screens and our javascript. It cannot prove BMW's own HMI: that needs a head unit.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { EventEmitter } from 'node:events';
import { untgz } from '../tar.mjs';

const require = createRequire(import.meta.url);
const https = require('https');

/** Unpacks a package .tgz into a new temp folder; returns the package root (the folder holding package.json). */
export function unpack(tgzFile) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'emx-hu-'));
  for (const f of untgz(fs.readFileSync(tgzFile))) {
    const target = path.join(dir, f.path);
    if (!target.startsWith(dir + path.sep)) throw new Error('package path leaves its folder: ' + f.path);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, f.bytes);
  }
  return fs.existsSync(path.join(dir, 'package', 'package.json')) ? path.join(dir, 'package') : dir;
}

class Component extends EventEmitter {
  constructor(hu, id, desc) {
    super();
    this.hu = hu;
    this.id = Number(id);
    this.name = desc.name;
    this.type = desc.type;
    this.visible = desc.properties?.Visible ? desc.properties.Visible.value === 1 : true;
    this.focusable = desc.properties?.Focusable ? desc.properties.Focusable.value !== 0 : false;
    this.cells = {};
    for (const [cell, v] of Object.entries(desc.rows?.[0] ?? {})) this.cells[cell] = { ...v };
  }
  setValue(row, cell, value, type) {
    this.hu.calls.push(['setValue', this.name, row, cell, value, type]);
    if (this.hu.fail.setValue) return Promise.reject(new Error('fake HMI refused setValue'));
    if (!(cell in this.cells)) return Promise.reject(new Error('INVALID_CELL ' + cell + ' on ' + this.name));
    if (type === 'Text' && /[^\x20-\x7e]/.test(String(value))) return Promise.reject(new Error('Text must be ASCII'));
    this.cells[cell] = { value, type };
    return Promise.resolve();
  }
  setProperty(prop, value, type) {
    this.hu.calls.push(['setProperty', this.name, prop, value, type]);
    if (prop === 'Visible') this.visible = value === 1;
    return Promise.resolve();
  }
  getId() { return this.id; }
}

class Rhmi extends EventEmitter {
  constructor(hu, ui) {
    super();
    this.hu = hu;
    this.byName = new Map();
    this.states = [];
    for (const [id, c] of Object.entries(ui.containers)) {
      const state = new Component(hu, id, { name: c.name, type: 'state' });
      state.items = Object.entries(c.components).map(([cid, d]) => new Component(hu, cid, d));
      this.byName.set(c.name, state);
      for (const item of state.items) this.byName.set(item.name, item);
      this.states.push(state);
    }
  }
  getByName(name) { return this.byName.get(name) ?? null; }
  mapEntryState(uuid, state) {
    this.hu.calls.push(['mapEntryState', uuid, state?.name]);
    if (!state) return Promise.reject(new Error('INVALID_COMPONENTID'));
    this.hu.entries.set(uuid, state);
    return Promise.resolve();
  }
  openEntryState(uuid) {
    const state = this.hu.entries.get(uuid);
    if (!state) return Promise.reject(new Error('INVALID_UUID'));
    this.hu.stack = [state.name];
    this.emit('applicationStackChanged', { ROOT_APP: [state.id] });
    return Promise.resolve();
  }
  openState(name) {
    const state = this.byName.get(name);
    if (!state || !state.items) return Promise.reject(new Error('INVALID_STATE ' + name));
    this.hu.stack.push(name);
    return Promise.resolve();
  }
  closeState(name) {
    this.hu.stack = this.hu.stack.filter((s) => s !== name);
    return Promise.resolve();
  }
}

/**
 * Starts the app of an unpacked package on a fake head unit.
 * opts: { hmi: 'ID7' | 'ID8', locale: 'en_GB', vin: '...' | null, vinStyle: 'promise' | 'callback' | 'value' | 'none' }
 */
export async function startApp(pkgDir, opts = {}) {
  const hmi = opts.hmi ?? 'ID7';
  const app = JSON.parse(fs.readFileSync(path.join(pkgDir, 'rhmiData', 'application.json'), 'utf8'));
  const desc = app.application.uiDescriptions.find((d) => d.hmi.includes(hmi));
  if (!desc) throw new Error('the package has no screens for ' + hmi);
  const ui = JSON.parse(fs.readFileSync(path.join(pkgDir, 'rhmiData', desc.uiDescriptionFilePath), 'utf8'));
  const hu = {
    hmi, calls: [], logs: [], entries: new Map(), stack: [], fail: opts.fail ?? {},
    texts: JSON.parse(fs.readFileSync(path.join(pkgDir, 'rhmiData', 'variantGroups', 'Common', 'texts', (opts.locale ?? 'en_GB') + '.json'), 'utf8')),
    entry: app.application.entryPoints[0],
  };
  let online = null;
  class OnlineApp extends EventEmitter {
    constructor() { super(); online = this; this.rhmiApplication = null; }
    start() {
      this.rhmiApplication = opts.noScreens ? null : new Rhmi(hu, ui);
      hu.rhmi = this.rhmiApplication;
      setTimeout(() => this.emit('appStatusProxyReady'), 0);
      return Promise.resolve();
    }
    registerActive() { hu.active = true; return Promise.resolve(); }
    registerHmiVisible() { hu.hmiVisible = true; return Promise.resolve(); }
    unregisterHmiVisible() { hu.hmiVisible = false; return Promise.resolve(); }
  }
  const vin = opts.vin ?? null;
  const style = opts.vinStyle ?? 'promise';
  const sdk = {
    OnlineApp,
    logging: { getSDKLogger: () => ({ info: (t) => hu.logs.push(['info', t]), warn: (t) => hu.logs.push(['warn', t]), error: (t) => hu.logs.push(['error', t]) }) },
  };
  if (style !== 'none') {
    sdk.getVin = (cb) => {
      if (style === 'callback') { setTimeout(() => cb(null, vin), 5); return undefined; }
      if (style === 'value') return vin;
      return Promise.resolve(vin);
    };
  }
  // the internet: opts.server(body, options) answers the app's https asks (an object, sent as JSON), or null / no
  // server for a car with no internet. Every ask is noted in hu.asked.
  hu.asked = [];
  https.request = (options, onResponse) => {
    const req = new EventEmitter();
    req.abort = () => {};
    req.end = (text) => {
      setTimeout(async () => {
        let answer = null;
        try {
          const body = JSON.parse(String(text));
          hu.asked.push({ host: options.host, path: options.path, method: options.method, body });
          answer = opts.server ? await opts.server(body, options) : null;
        } catch (e) { answer = null; }
        if (!answer) return req.emit('error', new Error('getaddrinfo ENOTFOUND ' + options.host));
        const res = new EventEmitter();
        onResponse(res);
        res.emit('data', Buffer.from(JSON.stringify(answer)));
        res.emit('end');
      }, 1);
    };
    return req;
  };
  // the app's require('oap-sdk') finds our stand-in, as the car's Store puts the generated one in node_modules
  const sdkDir = path.join(pkgDir, 'node_modules', 'oap-sdk');
  fs.mkdirSync(sdkDir, { recursive: true });
  fs.writeFileSync(path.join(sdkDir, 'index.js'), 'module.exports = global.__EMX_FAKE_SDK__;\n');
  global.__EMX_FAKE_SDK__ = sdk;
  // the car: opts.car (a FakeCar) answers through the head unit's diagnostic service; without one the app finds no
  // SOME/IP module, as on a head unit that has none. The installer writes the interface descriptions the manifest asks
  // for into someipInterfaces/; ours only carry the name (the app hands them to buildProxy unread).
  hu.dir = pkgDir;
  hu.car = opts.car ?? null;
  hu.carState = opts.carState ?? 'WOHNEN';
  hu.power = opts.power ?? 'FULL_ON_USER_ON';
  hu.subs = [];
  const someipDir = path.join(pkgDir, 'node_modules', 'someip');
  if (hu.car) {
    const manifest = JSON.parse(fs.readFileSync(path.join(pkgDir, 'manifest.json'), 'utf8'));
    const ifaceDir = path.join(pkgDir, 'someipInterfaces');
    fs.mkdirSync(ifaceDir, { recursive: true });
    for (const iface of Object.keys(manifest.proxies)) {
      fs.writeFileSync(path.join(ifaceDir, iface.replace(/\./g, '_') + '.json'), JSON.stringify({ name: iface }));
    }
    fs.mkdirSync(someipDir, { recursive: true });
    fs.writeFileSync(path.join(someipDir, 'index.js'), 'module.exports = global.__EMX_FAKE_SOMEIP__;\n');
    global.__EMX_FAKE_SOMEIP__ = fakeSomeip(hu);
  } else {
    fs.rmSync(someipDir, { recursive: true, force: true });
  }
  const main = path.join(pkgDir, JSON.parse(fs.readFileSync(path.join(pkgDir, 'package.json'), 'utf8')).main);
  for (const key of Object.keys(require.cache)) if (key.startsWith(pkgDir)) delete require.cache[key];
  require(main);
  await settle();
  hu.app = online;
  return new HeadUnit(hu);
}

const settle = (ms = 20) => new Promise((r) => setTimeout(r, ms));

/**
 * The head unit's SOME/IP binding as the car link uses it: buildProxy, init, subscribe, getValue, callMethod. The
 * diagnostic service answers through hu.car, each answer as the transport frames it (9 header bytes, the answering
 * unit at [6], then UDS); the car's state and the head unit's power come from hu.carState / hu.power.
 */
function fakeSomeip(hu) {
  const TASU = 'com.harman.infotainment.systemfunctions.tasu.tasu.InternalTasu';
  return {
    buildProxy(config, instance) {
      const iface = config.name;
      const subs = {};
      const proxy = {
        iface, instance,
        init: () => Promise.resolve(),
        subscribe: ({ name, onReceive }) => { (subs[name] = subs[name] || []).push(onReceive); hu.subs.push({ iface, name, onReceive }); return Promise.resolve(); },
        getValue: (field) => {
          if (iface === 'de.bmw.infrastructure.VehicleCondition') return Promise.resolve({ statusConditionVehicle: hu.carState });
          if (iface === 'de.bmw.infotainment.lifecycle.lifecycle.Lifecycle') return Promise.resolve(hu.power);
          return Promise.reject(new Error('no getter ' + field));
        },
        callMethod: (method, params) => {
          if (iface !== TASU || method !== 'sendTasuRequest') return Promise.reject(new Error('no method ' + method));
          const data = Array.from(params.udsData);
          hu.calls.push(['uds', params.targetAddress, params.serviceID, data]);
          const answers = hu.car.answer(params.targetAddress, params.serviceID, data);
          answers.forEach(([unit, uds], i) => setTimeout(() => {
            const frame = Buffer.from([0, 0, 0, 0, 0, 0, unit, 0, 0, ...uds]);
            for (const fn of subs.sendTasuResponse || []) fn({ udsResponse: frame, errorCode: 'NO_ERROR' });
          }, 5 + i * 3));
          return Promise.resolve('NO_ERROR');
        },
        shutdown: () => Promise.resolve(),
      };
      return Promise.resolve(proxy);
    },
  };
}

export class HeadUnit {
  constructor(hu) { this.hu = hu; }
  get calls() { return this.hu.calls; }
  get logs() { return this.hu.logs; }
  /** The https asks the app made: { host, path, method, body } each. */
  get asked() { return this.hu.asked; }
  get active() { return !!this.hu.active; }
  get open() { return this.hu.stack[this.hu.stack.length - 1] ?? null; }
  /** Taps the app's tile in the apps menu. */
  async tapTile() {
    this.hu.app.emit('entryPointExecute', this.hu.entry.uuid, 'TOUCH', this.hu.entry.name);
    await settle(60);
  }
  /** Presses a focusable, visible button of the open screen by its name. */
  async press(name) {
    const state = this.hu.rhmi.getByName(this.open);
    const item = state?.items.find((i) => i.name === name);
    if (!item) throw new Error(name + ' is not on the open screen ' + this.open);
    if (!item.visible || !item.focusable) throw new Error(name + ' cannot be pressed');
    item.emit('action', { row: 0 });
    await settle(40);
  }
  async back() {
    if (this.hu.stack.length > 1) this.hu.stack.pop();
    await settle();
  }
  /** A cell's text as the HMI shows it: StringIds through the locale's texts. */
  cellText(cell) {
    if (!cell) return '';
    return cell.type === 'StringId' ? (this.hu.texts[cell.value] ?? '[' + cell.value + ']') : String(cell.value ?? '');
  }
  /** The open screen: { name, title, items: [{ name, kind, text, value, button }] } of visible items. */
  screen() {
    const state = this.hu.rhmi.getByName(this.open);
    if (!state) return null;
    const items = [];
    let title = '';
    for (const it of state.items) {
      if (it.type === 'title') { title = this.cellText(it.cells.Text); continue; }
      if (!it.visible) continue;
      const c = it.cells;
      const text = this.cellText(c.Text ?? c.Text1stCol ?? c.PrimaryText);
      const value = this.cellText(c.Text2ndCol ?? (c.FrequencyVisible?.value ? c.FrequencyText : null));
      items.push({ name: it.name, text, value, button: it.focusable });
    }
    return { name: state.name, title, items };
  }
  /** The open screen as text lines. */
  render() {
    const s = this.screen();
    if (!s) return '(no screen open)';
    const width = 64;
    const lines = ['+' + '-'.repeat(width) + '+', '| ' + (s.title + ' [' + s.name + ']').padEnd(width - 1) + '|', '+' + '-'.repeat(width) + '+'];
    for (const it of s.items) {
      const text = (it.button ? '> ' : '  ') + it.text + (it.value ? '  ' + it.value : '');
      for (let i = 0; i < text.length || i === 0; i += width - 2) lines.push('| ' + text.slice(i, i + width - 2).padEnd(width - 1) + '|');
    }
    lines.push('+' + '-'.repeat(width) + '+');
    return lines.join('\n');
  }
}
