// MAX Screen app builder (our own code). From an app folder (app.json + main.js + texts/<lang>.json) it writes the
// OAP package the car installs: package.json, the screens for iDrive 7 (ID7) and iDrive 8 (ID8) in BMW's RHMI form
// (rhmiData/), the texts in every head-unit language, the tile icon, the SOME/IP manifest and access tables, and our
// javascript. The car's Store adds the oap-sdk module from a BMW app already on the car: we never ship BMW code.
//
//   node kit/gen.mjs <app folder> [--out dist]      -> dist/<id>@<version>.tgz and dist/<id>@<version>.json
//
// Every screen only shows texts and rows; all fixed texts are StringIds (the HMI shows them in its own language),
// values set at run time are plain ASCII text (kit/runtime/screen.js).
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { tgz } from './tar.mjs';
import { BRAND_ACCENT, icon } from './png.mjs';

const KIT = path.dirname(fileURLToPath(import.meta.url));
export const RUNTIME = path.join(KIT, 'runtime', 'screen.js');

/** Head-unit text files (rhmiData/variantGroups/Common/texts/<locale>.json) and which of our languages each shows. */
export const LOCALES = {
  ar_AE: 'en', cs_CZ: 'en', da_DK: 'en', de_DE: 'de', el_GR: 'en', en_GB: 'en', en_US: 'en', es_ES: 'es', es_MX: 'es',
  fi_FI: 'en', fr_CA: 'en', fr_FR: 'en', he_IL: 'en', hu_HU: 'en', id_ID: 'en', it_IT: 'it', ja_JP: 'ja', ko_KR: 'ko',
  nl_BE: 'en', nl_NL: 'en', no_NO: 'en', pl_PL: 'en', pt_BR: 'en', pt_PT: 'en', ro_RO: 'ro', ru_RU: 'ru', sk_SK: 'en',
  sl_SI: 'en', sv_SE: 'en', th_TH: 'en', tr_TR: 'tr', uk_UA: 'en', vi_VN: 'en', zh_CN: 'zh', zh_TW: 'en',
};
/** Our 10 languages, as in the launcher. */
export const LANGUAGES = ['en', 'de', 'es', 'it', 'ja', 'ko', 'ro', 'ru', 'tr', 'zh'];

const ID = /^[a-z][a-z0-9_]{2,30}$/;
const VERSION = /^\d+\.\d+\.\d+$/;
const NAME = /^[A-Za-z][A-Za-z0-9_]{1,40}$/;
// check: a pressable row with a value column (a tick list: the app writes the mark into the value)
const KIND = ['button', 'info', 'check', 'label'];
/** The platform's own entry point place: the apps menu (insertionStateId/FocusId as BMW's apps use them). */
const APPS_MENU = { insertionStateId: 20974, insertionFocusId: 2 };

/** A stable UUID (name-based, SHA-1, version 5 layout) so the same app keeps the same ids in every build. */
export function uuidFor(...parts) {
  const h = crypto.createHash('sha1').update('esysmax-max-screen\n' + parts.join('\n')).digest();
  h[6] = (h[6] & 0x0f) | 0x50;
  h[8] = (h[8] & 0x3f) | 0x80;
  const x = h.subarray(0, 16).toString('hex');
  return x.slice(0, 8) + '-' + x.slice(8, 12) + '-' + x.slice(12, 16) + '-' + x.slice(16, 20) + '-' + x.slice(20, 32);
}

const sid = (spec, key) => 'SID_' + spec.id.toUpperCase() + '_' + key;

/** Checks an app.json; returns a list of problems (empty when good). */
export function checkSpec(spec, texts) {
  const bad = [];
  if (!ID.test(spec.id ?? '')) bad.push('id must be 3-31 of a-z 0-9 _');
  if (!VERSION.test(spec.version ?? '')) bad.push('version must be x.y.z');
  if (!/^[A-Z0-9]{4}$/.test(spec.loggingId ?? '')) bad.push('loggingId must be 4 of A-Z 0-9');
  if (!Array.isArray(spec.screens) || !spec.screens.length) bad.push('at least one screen');
  const names = new Set();
  const keys = new Set([spec.title]);
  for (const s of spec.screens ?? []) {
    if (!NAME.test(s.name ?? '') || names.has(s.name)) bad.push('screen name ' + s.name + ' bad or twice');
    names.add(s.name);
    keys.add(s.title);
    for (const it of s.items ?? []) {
      if (!NAME.test(it.name ?? '') || names.has(it.name)) bad.push('item name ' + it.name + ' bad or twice');
      names.add(it.name);
      if (!KIND.includes(it.kind)) bad.push('item ' + it.name + ': kind must be ' + KIND.join('/'));
      if (it.text) keys.add(it.text);
    }
  }
  for (const lang of LANGUAGES) {
    const t = texts[lang];
    if (!t) { bad.push('texts/' + lang + '.json missing'); continue; }
    for (const k of keys) if (typeof t[k] !== 'string' || !t[k]) bad.push(lang + ': text ' + k + ' missing');
  }
  if (keys.size > 400) bad.push('too many texts (the HMI string bundle holds 1024 for both head units)');
  return bad;
}

/** Component layout for one item on one head unit. */
function widgetOf(item, hmi) {
  if (item.kind === 'label') return { type: 'label', widget: hmi === 'ID8' ? 'LT_ScrollLabel' : 'LT_Label_4Row_1TextDyn', focus: 0 };
  if (item.kind === 'info' || item.kind === 'check') {
    return { type: 'button', widget: hmi === 'ID8' ? 'LT_Button_MediaEntry_1Row' : 'LT_Button_1Row_2Col7030_2Text', focus: item.kind === 'check' ? 3 : 0 };
  }
  return { type: 'button', widget: hmi === 'ID8' ? 'LT_Button_MediaEntry_1Row' : 'LT_Button_1Row', focus: 3 };
}

function rowOf(spec, item, hmi) {
  const fixed = (key) => ({ value: key ? sid(spec, key) : '', type: key ? 'StringId' : 'Text' });
  if (item.kind === 'label') return { Text: fixed(item.text) };
  if (hmi === 'ID8') {
    return {
      PrimaryText: fixed(item.text),
      FrequencyText: { value: '', type: 'Text' },
      FrequencyVisible: { value: item.kind === 'info' || item.kind === 'check', type: 'Bool' },
      IconVisible: { value: false, type: 'Bool' },
      ProgressVisible: { value: false, type: 'Bool' },
      IsPlaying: { value: false, type: 'Bool' },
    };
  }
  if (item.kind === 'info' || item.kind === 'check') return { Text1stCol: fixed(item.text), Text2ndCol: { value: '', type: 'Text' } };
  return { Text: fixed(item.text) };
}

/**
 * The screens for one head unit: { xml, ui } (application.xml text, uiDescription.json object) and the ids. States are
 * numbered 1.. in spec order on both head units (the platform keeps state ids the same for iDrive 7 and 8); every
 * other id comes from one counter from 100 up.
 */
export function screensFor(spec, hmi) {
  let next = 100;
  const lines = ['<?xml version="1.0" encoding="UTF-8"?>', '<application>'];
  const containers = {};
  spec.screens.forEach((screen, i) => {
    const stateId = i + 1;
    const wide = hmi === 'ID8' ? 'LT_State_Wide_List' : 'LT_State_Wide';
    lines.push(`    <container id="${stateId}" type="state" widget="${wide}">`);
    const titleId = next++, titleGroup = next++, listGroup = next++;
    lines.push(`        <layoutGroup id="${titleGroup}" name="Titlebar">`);
    lines.push(`            <component id="${titleId}" type="title">`, '                <property id="2" value="1"/>', '            </component>');
    lines.push('        </layoutGroup>');
    lines.push(`        <layoutGroup id="${listGroup}" name="List">`, '            <property id="3" value="1"/>');
    const components = {
      [titleId]: { type: 'title', name: screen.name + '_Title', properties: { Visible: { value: 1, type: 'UInt' } }, rows: [{ Text: { value: sid(spec, screen.title), type: 'StringId' } }] },
    };
    const items = [...(screen.items ?? [])];
    // iDrive 8's description carries a hidden marker, so the app knows which cells its rows have
    if (hmi === 'ID8' && i === 0) items.push({ name: 'EMX_HMI_ID8', kind: 'label', hidden: true });
    for (const item of items) {
      const id = next++;
      const w = widgetOf(item, hmi);
      const visible = item.hidden ? 0 : 1;
      lines.push(`            <component id="${id}" type="${w.type}" widget="${w.widget}">`);
      lines.push(`                <property id="2" value="${visible}"/>`, `                <property id="3" value="${w.focus}"/>`, '            </component>');
      components[id] = {
        type: w.type,
        name: item.name,
        properties: { Visible: { value: visible, type: 'UInt' }, Focusable: { value: w.focus, type: 'UInt' } },
        rows: [rowOf(spec, item, hmi)],
      };
    }
    lines.push('        </layoutGroup>', '    </container>');
    const container = { type: 'state', name: screen.name };
    if (hmi === 'ID7' && i > 0) container.properties = { ParentState: { value: 1, type: 'UInt' } };
    container.components = components;
    containers[stateId] = container;
  });
  lines.push('</application>', '');
  return { xml: lines.join('\n'), ui: { schemaVersion: '1.3.0', containers } };
}

/** The texts file of one head-unit locale: every SID in the language that locale shows (English when we have none). */
export function textsFor(spec, texts, locale) {
  const lang = LOCALES[locale] ?? 'en';
  const out = { SID_TEMP_EMPTY: '' };
  for (const key of Object.keys(texts.en).sort()) out[sid(spec, key)] = (texts[lang] ?? {})[key] || texts.en[key];
  return out;
}

const PROXIES = {
  'de.bmw.infotainment.telematic.oapcontroller.OAPController': '*',
  'de.bmw.infotainment.hmi.remote.RemoteHmi': '*',
  'de.bmw.infotainment.hmi.remote.RemoteHmiApplication': '*',
  'de.bmw.infotainment.hmi.entrypoint.EntryPoint': '*',
  'de.bmw.infotainment.hmi.entrypoint.EntryPointManager': '*',
  'de.bmw.infotainment.hmi.resourcemanagement.ResourceManager': '*',
  'de.bmw.infotainment.hmi.resourcemanagement.ResourceBundle': '*',
  'de.bmw.infotainment.hmi.resourcemanagement.StringBundle': '*',
  'de.bmw.infotainment.telematic.oap.PrivateEntryPoint': { instances: ['${userId}'], methods: ['registerEntryPoint', 'unregisterEntryPoint', 'setSelected', 'setAvailability'] },
  'de.bmw.infotainment.telematic.provisioning.Provisioning': { instances: '1', broadcasts: ['provisioningDataJSON'], methods: ['getValueJSON', 'setFilterForProvisioningData'] },
  'de.bmw.infotainment.vehicle.Vehicle': '*',
  'de.bmw.infrastructure.EnvironmentalInformation': '*',
  'de.bmw.infotainment.certification.Certification': '*',
  'de.bmw.infotainment.hmi.hmicontext.HMIContext': { instances: ['HMI_CID'], attributes: { currentDisplayLanguage: 'rs' } },
  'de.bmw.infotainment.hmi.hmicontext2.HMIContext2': { instances: ['1'], attributes: { currentDisplayLanguage: 'rs' } },
  'de.bmw.infotainment.hmi.entrypoint2.EntryPoint2': '*',
  'de.bmw.infotainment.hmi.entrypoint2.EntryPointManager2': '*',
  'de.bmw.infotainment.hmi.remote2.RemoteHmi2': '*',
  'de.bmw.infotainment.hmi.remote2.RemoteHmiApplication2': '*',
  'de.bmw.infotainment.hmi.resourcemanagement2.ResourceManager2': '*',
  'de.bmw.infotainment.hmi.resourcemanagement2.ResourceBundle2': '*',
  'de.bmw.infotainment.hmi.resourcemanagement2.StringBundle2': '*',
  'de.bmw.infotainment.telematic.oap.PrivateEntryPoint2': { instances: ['${userId}'], methods: ['genericMethod'] },
  // the car link (apps/max_cockpit/carlink.js): the head unit's own diagnostic service, and the two states its sleep
  // guard reads (the car locked and left; the head unit off), so nothing keeps a parked car awake
  'com.harman.infotainment.systemfunctions.tasu.tasu.InternalTasu': { instances: 'SystemFunctionsInternalTasuInst1', methods: ['sendTasuRequest'], broadcasts: ['sendTasuResponse'] },
  'de.bmw.infrastructure.VehicleCondition': { instances: '1', attributes: { VehicleCondition: 'rs', vehicleConditionNoCrc: 'rs' } },
  'de.bmw.infotainment.lifecycle.lifecycle.Lifecycle': { instances: 'Front', attributes: { powerStateDetailed: 'rs' } },
};

function access(domain, iface) {
  return {
    _typeName: 'joynr.infrastructure.DacTypes.MasterAccessControlEntry', uid: '${APPNAME}', domain, interfaceName: iface,
    defaultRequiredTrustLevel: 'HIGH', possibleRequiredTrustLevels: [], defaultRequiredControlEntryChangeTrustLevel: 'HIGH',
    possibleRequiredControlEntryChangeTrustLevels: [], operation: '*', defaultConsumerPermission: 'YES', possibleConsumerPermissions: [],
  };
}

const PERMISSIONS = {
  masterAccessTable: [
    access('de.bmw.infotainment.telematic.oap.oapcontroller', 'de/bmw/infotainment/telematic/oapcontroller/OAPController'),
    access('de.bmw.infotainment.telematic.oap.appStatus_${APPNAME}', 'de/bmw/infotainment/telematic/oap/appstatus/AppStatus'),
    access('de.bmw.infotainment.telematic.oap.appstart', 'de/bmw/infotainment/telematic/oap/appstart/AppStart'),
    access('de.bmw.infotainment.telematic.oap.privateEntryPoint_${APPNAME}', 'de/bmw/infotainment/telematic/oap/privateentrypoint/PrivateEntryPoint'),
  ],
  mediatorAccessTable: [],
  ownerAccessTable: [],
  masterRegistrationTable: [{
    _typeName: 'joynr.infrastructure.DacTypes.MasterRegistrationControlEntry', uid: '${APPNAME}',
    domain: 'de.bmw.infotainment.telematic.oap.heartbeat_${APPNAME}', interfaceName: 'de/bmw/infotainment/telematic/oap/heartbeat/HeartbeatMonitor',
    defaultRequiredTrustLevel: 'HIGH', possibleRequiredTrustLevels: [], defaultRequiredControlEntryChangeTrustLevel: 'HIGH',
    possibleRequiredControlEntryChangeTrustLevels: [], defaultProviderPermission: 'YES', possibleProviderPermissions: [],
  }],
  mediatorRegistrationTable: [],
  ownerRegistrationTable: [],
  domainRoleTable: [],
};

const json = (value) => Buffer.from(JSON.stringify(value, null, 2) + '\n', 'utf8');

/** Reads an app folder: { spec, texts, main, extra } (extra: other .js files the app requires as './x'). */
export function readApp(dir) {
  const spec = JSON.parse(fs.readFileSync(path.join(dir, 'app.json'), 'utf8'));
  const texts = {};
  for (const lang of LANGUAGES) {
    const file = path.join(dir, 'texts', lang + '.json');
    if (fs.existsSync(file)) texts[lang] = JSON.parse(fs.readFileSync(file, 'utf8'));
  }
  const extra = fs.readdirSync(dir).filter((f) => f.endsWith('.js') && f !== 'main.js').sort();
  return { spec, texts, dir, extra };
}

/** Every file of the package, as [{ path, bytes }] under package/ (as npm pack writes it). */
export function packageFiles(app) {
  const { spec, texts, dir, extra } = app;
  const problems = checkSpec(spec, texts);
  if (problems.length) throw new Error(spec.id + ': ' + problems.join('; '));
  const files = [];
  const add = (p, bytes) => files.push({ path: 'package/' + p, bytes });
  const iconName = spec.id + '_icon.png';
  add('package.json', json({
    name: spec.id, version: spec.version, description: spec.description ?? spec.id, main: 'javascript/app.js', private: false,
    author: 'NBT CarPlay contributors', license: 'GPL-3.0-only', engines: { node: '>=8.7.0' },
    oapAppSettings: {
      maxDiskUsage: 10485760, cpuLimit: 30, memoryThresholdKB: 98304, priority: 'PRIO_LOW', visibility: 'FOREGROUND',
      latencyClass: 'FOREGROUND', loggingId: spec.loggingId, userLoginRequired: false, backgroundPriority: 200, someipManifest: 'manifest.json',
    },
    files: ['config', 'rhmiData', 'javascript', 'package.json', 'npm-shrinkwrap.json', 'permissions.json', 'manifest.json', 'NOTICE.txt'],
    mguHmi: spec.mguHmi ?? ['ID7', 'ID8'],
  }));
  add('npm-shrinkwrap.json', json({ name: spec.id, version: spec.version, lockfileVersion: 1 }));
  add('manifest.json', json({ proxies: PROXIES, services: { 'de.bmw.infotainment.telematic.oap.AppStatus': { instances: ['${userId}'] } } }));
  add('permissions.json', json(PERMISSIONS));
  // newer oap-sdk versions build an app's screens and entry point only with these on
  add('config/base.json', json({ rhmiLoadingEnabled: true, entryPointLoadingEnabled: true }));
  add('NOTICE.txt', Buffer.from(spec.id + ' ' + spec.version + ', part of NBT CarPlay: https://github.com/kdrcoding/bmw-headunit-carplay\nFree software under the GNU General Public License version 3 only (GPL-3.0-only); the source is in that repository.\nNot made, approved or supported by BMW AG.\n', 'utf8'));
  const hmis = spec.mguHmi ?? ['ID7', 'ID8'];
  add('rhmiData/application.json', json({
    schemaVersion: '1.3.0',
    application: {
      uuid: uuidFor(spec.id, 'application'), type: 'OnlineApp', name: spec.id, vendor: 'NBT CarPlay', version: spec.version, defaultLanguage: 'en_GB',
      uiDescriptions: hmis.map((h) => ({ applicationFilePath: `./uiDescriptions/${h}/application.xml`, uiDescriptionFilePath: `./uiDescriptions/${h}/uiDescription.json`, hmi: [h] })),
      stringBundleUuid: uuidFor(spec.id, 'strings'),
      resourceBundleUuid: uuidFor(spec.id, 'resources'),
      variantGroups: [{ stringsPath: './variantGroups/Common/texts', resourcesPath: './variantGroups/Common/images', hmi: hmis, brands: ['BMW'] }],
      entryPoints: [{
        name: spec.id, uuid: uuidFor(spec.id, 'entry'), textId: sid(spec, spec.title), icon: iconName, ...APPS_MENU,
        insertionMode: 'INSERT_BELOW', insertionOrder: 0, insertionPriority: 0, previewType: 'NONE', bookmarkable: true,
        private: null, appearance: 'DEFAULT', isGroupHeader: false, insertionGroup: 0,
      }],
    },
  }));
  for (const h of hmis) {
    const s = screensFor(spec, h);
    add(`rhmiData/uiDescriptions/${h}/application.xml`, Buffer.from(s.xml, 'utf8'));
    add(`rhmiData/uiDescriptions/${h}/uiDescription.json`, Buffer.from(JSON.stringify(s.ui), 'utf8'));
  }
  for (const locale of Object.keys(LOCALES)) add(`rhmiData/variantGroups/Common/texts/${locale}.json`, Buffer.from(JSON.stringify(textsFor(spec, texts, locale)), 'utf8'));
  add('rhmiData/variantGroups/Common/images/' + iconName, icon({ accent: spec.accent ?? BRAND_ACCENT, stripes: spec.stripes ?? null, lines: spec.mark ?? [[0.3, 0.68, 0.3, 0.32], [0.3, 0.32, 0.5, 0.55], [0.5, 0.55, 0.7, 0.32], [0.7, 0.32, 0.7, 0.68]] }));
  // our javascript: the app's main.js as app.js, its helpers beside it, the kit runtime as screen.js
  const ours = (f, text) => Buffer.from(text, 'utf8');
  add('javascript/app.js', ours('main.js', fs.readFileSync(path.join(dir, 'main.js'), 'utf8')));
  for (const f of extra) add('javascript/' + f, ours(f, fs.readFileSync(path.join(dir, f), 'utf8')));
  // data files the app reads (apps/<id>/data/*, e.g. faults.gz) go beside its javascript
  const data = path.join(dir, 'data');
  if (fs.existsSync(data)) for (const f of fs.readdirSync(data).sort()) add('javascript/' + f, fs.readFileSync(path.join(data, f)));
  add('javascript/screen.js', ours('screen.js', fs.readFileSync(RUNTIME, 'utf8')));
  const kinds = {};
  for (const s of spec.screens) for (const it of s.items ?? []) kinds[it.name] = it.kind;
  add('javascript/app-spec.json', json({ id: spec.id, version: spec.version, screens: spec.screens.map((s) => s.name), kinds }));
  return files;
}

/** Builds one app: writes <out>/<id>@<version>.tgz and returns its catalog entry (size, sha256). */
export function buildApp(dir, out) {
  const app = readApp(dir);
  const files = packageFiles(app);
  const bytes = tgz(files);
  const name = app.spec.id + '@' + app.spec.version + '.tgz';
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(path.join(out, name), bytes);
  const sha256 = crypto.createHash('sha256').update(bytes).digest('hex');
  // The tile icon beside the package too: the Store shows it in its list before the app is installed (PUBLISHING.md,
  // "icon": a PNG of at most 128 KiB, relative to the catalog), as it does for the GitHub sources' icon.png.
  const iconBytes = files.find((f) => f.path.endsWith('/images/' + app.spec.id + '_icon.png')).bytes;
  if (iconBytes.length > 128 * 1024) throw new Error(app.spec.id + ': icon over 128 KiB');
  const iconName = app.spec.id + '@' + app.spec.version + '.png';
  fs.writeFileSync(path.join(out, iconName), iconBytes);
  const t = app.texts;
  const entry = {
    id: app.spec.id, kind: 'app', title: t.en[app.spec.title], description: t.en[app.spec.store ?? ''] ?? app.spec.description ?? '',
    author: 'NBT CarPlay contributors', version: app.spec.version, artifact: { name, size: bytes.length, sha256 },
    icon: iconName, iconSha256: crypto.createHash('sha256').update(iconBytes).digest('hex'),
    uninstallable: true, mguHmi: app.spec.mguHmi ?? ['ID7', 'ID8'],
    texts: Object.fromEntries(LANGUAGES.filter((l) => l !== 'en').map((l) => [l === 'zh' ? 'zh-CN' : l, { title: t[l][app.spec.title], description: t[l][app.spec.store ?? ''] ?? '' }])),
  };
  fs.writeFileSync(path.join(out, app.spec.id + '@' + app.spec.version + '.json'), JSON.stringify(entry, null, 2) + '\n');
  return entry;
}

function main(args) {
  const outAt = args.indexOf('--out');
  const out = outAt >= 0 ? args[outAt + 1] : path.join(KIT, '..', 'dist');
  const dirs = args.filter((a, i) => !a.startsWith('--') && (outAt < 0 || i !== outAt + 1));
  for (const dir of dirs) {
    const e = buildApp(path.resolve(dir), out);
    console.log(e.artifact.name + '  ' + e.artifact.size + ' bytes  sha256 ' + e.artifact.sha256);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
