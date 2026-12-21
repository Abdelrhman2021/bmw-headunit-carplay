#!/usr/bin/env node
// Screen previews of the BUILT packages: runs each app on the fake head unit, walks its screens, and draws every one as
// a dark car-screen page at the MGU sizes (1920x720, 1280x480), then a headless browser takes the pictures. A row whose
// text would be cut off is outlined red and counted. This is our picture of the screens: in the car the HMI draws the
// rows in its own style, so it checks fit, order and wording, not BMW's exact look.
//
//   node kit/fake/preview.mjs [--out dist/previews] [--apps dir] [--locales en_GB,de_DE] [--hmi ID7,ID8] [--walks scan,ambient]
//   (--walks: only the walks whose label starts with one of these)
//
// Prints one line per picture and "overflow N"; exit code 1 when any row overflows.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { buildApp } from '../gen.mjs';
import { startApp, unpack } from './head-unit.mjs';
import { FakeCar } from './car.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const argOf = (name, fallback) => { const i = process.argv.indexOf(name); return i >= 0 ? process.argv[i + 1] : fallback; };
export const SIZES = [[1920, 720], [1280, 480]];
const ACCENT = '#E07A2F';

/**
 * The walks: [label, steps, how?]. Steps are a button name, 'back', or { prefix: 'B_', type: '126' } (presses the
 * section's key buttons). how: { vin: null } a car that gives no VIN; { car: true } a fake car behind the link.
 */
export const WALKS = {
  max_cockpit: [
    ['main', []],
    ['main-no-vin', [], { vin: null }],
    ['car', ['goCar']],
    ['about', ['goAbout']],
    ['codings-models', ['goCodings']],
    ['codings-list-g20', ['goCodings', 'L_model1']],
    ['codings-list-f30', ['goCodings', 'L_model5']],
    ['codings-change', ['goCodings', 'L_model1', 'L_change3']],
    ['codings-change-long', ['goCodings', 'L_model1', 'L_change14']],
    ['codings-change-module', ['goCodings', 'L_model7', 'L_change8']],
    ['battery-start', ['goBattery']],
    ['battery-good', ['goBattery', { prefix: 'B_', type: '126' }]],
    ['battery-low', ['goBattery', { prefix: 'B_', type: '122' }]],
    ['battery-charger', ['goBattery', 'B_chargerOn', { prefix: 'B_', type: '138' }]],
    ['checklist-start', ['goChecklist']],
    ['checklist-half', ['goChecklist', 'K_step1', 'K_step2', 'K_step3', 'K_step4']],
    ['checklist-ready', ['goChecklist', 'K_step1', 'K_step2', 'K_step3', 'K_step4', 'K_step5', 'K_step6', 'K_step7', 'K_step8']],
    ['convert-main', ['goConvert']],
    ['convert-pressure', ['goConvert', 'U_conv1', { prefix: 'U_', type: '2' }, 'U_keyDot', { prefix: 'U_', type: '4' }]],
    ['convert-fuel-uk', ['goConvert', 'U_conv4', { prefix: 'U_', type: '65' }, 'U_keyDot', { prefix: 'U_', type: '7' }]],
    ['convert-temp-swapped', ['goConvert', 'U_conv5', { prefix: 'U_', type: '21' }, 'U_keySwap']],
    ['scan-start', ['goScan'], { car: true }],
    ['scan-found', ['goScan', 'S_read', { wait: 'S_say_found' }], { car: true }],
    ['scan-no-link', ['goScan', 'S_read', { wait: 'S_say_noLink' }]],
    ['ambient-start', ['goAmbient'], { car: true }],
    ['ambient-blue', ['goAmbient', 'A_c_blue', { wait: 'A_say_on' }], { car: true }],
    ['ambient-back', ['goAmbient', 'A_c_blue', { wait: 'A_say_on' }, 'A_carColour', { wait: 'A_say_back' }], { car: true }],
  ],
};

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** One screen as a page of width x height; the page marks its own overflowing rows (data-overflow on <body>). */
export function pageFor(screen, { width, height, iconData, hmi, appTitle }) {
  const k = height / 720;
  const px = (n) => Math.round(n * k) + 'px';
  const rows = screen.items.map((it, i) => {
    const cls = it.button ? 'row button' + (i === screen.items.findIndex((x) => x.button) ? ' focus' : '') : (it.value ? 'row info' : 'row label');
    const value = it.value ? `<span class="value">${esc(it.value)}</span>` : '';
    return `<div class="${cls}"><span class="text">${esc(it.text)}</span>${value}${it.button ? '<span class="chev"></span>' : ''}</div>`;
  }).join('');
  return `<!DOCTYPE html><html><head><meta charset="utf-8"><style>
  *{box-sizing:border-box;margin:0;padding:0}
  html,body{width:${width}px;height:${height}px;overflow:hidden;background:#050608;color:#f2f3f5;
    font-family:"Segoe UI",system-ui,sans-serif;-webkit-font-smoothing:antialiased}
  .screen{position:absolute;inset:0;background:radial-gradient(120% 140% at 0% 0%,#1b1f26 0%,#0a0b0e 55%,#050608 100%)}
  .bar{height:${px(96)};display:flex;align-items:center;gap:${px(22)};padding:0 ${px(48)};border-bottom:1px solid #22262d}
  .bar img{width:${px(56)};height:${px(56)};border-radius:${px(12)}}
  .bar .t{font-size:${px(36)};font-weight:600;letter-spacing:.01em}
  .bar .app{margin-left:auto;font-size:${px(22)};color:#8b919c}
  .list{position:absolute;top:${px(96)};left:${px(220)};right:${px(220)};bottom:0;overflow:hidden;padding-top:${px(10)}}
  .row{display:flex;align-items:center;min-height:${px(84)};padding:0 ${px(30)};border-bottom:1px solid #1a1d22;
    font-size:${px(30)};line-height:1.3}
  .row .text{flex:1 1 auto;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .row.label{color:#b9bec7;font-size:${px(27)};padding-top:${px(12)};padding-bottom:${px(12)}}
  .row.label .text{white-space:normal;display:-webkit-box;-webkit-line-clamp:4;-webkit-box-orient:vertical}
  .row.info .text{color:#9aa0aa}
  /* iDrive 7 info rows are BMW's 2-column 70/30 widget: the value gets the narrow right column */
  .row .value{flex:0 0 auto;margin-left:${px(24)};font-weight:600;color:#fff;max-width:${hmi === 'ID7' ? '30%' : '45%'};white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .row.button{font-weight:500}
  .row .chev{flex:0 0 auto;width:${px(14)};height:${px(14)};margin-left:${px(20)};border-right:${px(3)} solid #6d737d;border-top:${px(3)} solid #6d737d;transform:rotate(45deg)}
  .row.focus{background:linear-gradient(90deg,rgba(224,122,47,.22),rgba(224,122,47,.04));border-radius:${px(10)};
    box-shadow:inset ${px(5)} 0 0 ${ACCENT}}
  .row.focus .chev{border-color:${ACCENT}}
  .over{outline:${px(4)} solid #ff2d2d;outline-offset:-${px(4)}}
  .tag{position:absolute;right:${px(16)};bottom:${px(12)};font-size:${px(18)};color:#5c626c}
  </style></head><body><div class="screen">
  <div class="bar"><img src="${iconData}" alt=""><span class="t">${esc(screen.title)}</span><span class="app">${esc(appTitle)}</span></div>
  <div class="list">${rows}</div>
  <div class="tag">${hmi} · ${width}x${height} · fake car preview</div>
  </div><script>
  var n = 0;
  document.querySelectorAll('.row').forEach(function (r) {
    var t = r.querySelector('.text'), v = r.querySelector('.value');
    var cut = t.scrollWidth > t.clientWidth + 1 || t.scrollHeight > t.clientHeight + 1 || (v && v.scrollWidth > v.clientWidth + 1);
    if (cut) { r.classList.add('over'); n++; }
  });
  document.title = 'overflow=' + n;
  </script></body></html>`;
}

export function findBrowser() {
  const list = [
    // Chrome first: headless Edge on Windows hands off to a background process and prints no --dump-dom
    process.env.EMX_BROWSER,
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    '/usr/bin/chromium', '/usr/bin/google-chrome',
  ].filter(Boolean);
  return list.find((p) => fs.existsSync(p)) ?? null;
}

/** Headless picture of a page; returns how many rows overflow (read from the page's title via --dump-dom). */
export function shoot(browser, htmlFile, pngFile, width, height, profile) {
  const common = ['--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', '--no-default-browser-check',
    '--user-data-dir=' + profile, '--force-device-scale-factor=1', `--window-size=${width},${height}`];
  const url = pathToFileURL(htmlFile).href;
  execFileSync(browser, [...common, '--screenshot=' + pngFile, url], { stdio: 'ignore', timeout: 60000 });
  const dom = execFileSync(browser, [...common, '--dump-dom', url], { encoding: 'utf8', timeout: 60000, stdio: ['ignore', 'pipe', 'ignore'] });
  const m = /<title>overflow=(\d+)<\/title>/.exec(dom);
  return m ? Number(m[1]) : -1;
}

async function walk(hu, steps) {
  await hu.tapTile();
  for (const step of steps) {
    if (step === 'back') await hu.back();
    else if (step.wait) {
      // an answer from the fake car: wait until the screen shows it
      for (let i = 0; i < 1500 && !hu.screen().items.some((it) => it.name === step.wait); i++) await new Promise((r) => setTimeout(r, 10));
      if (!hu.screen().items.some((it) => it.name === step.wait)) throw new Error('never showed ' + step.wait);
    } else if (typeof step === 'object') for (const ch of step.type) await hu.press((step.prefix || '') + (step.key || 'key') + ch);
    else await hu.press(step);
  }
  return hu.screen();
}

async function main() {
  process.setMaxListeners(0); // every walk starts one more app in this process
  const out = path.resolve(argOf('--out', path.join(ROOT, 'dist', 'previews')));
  const appsDir = path.resolve(argOf('--apps', path.join(ROOT, 'apps')));
  const locales = argOf('--locales', 'en_GB,de_DE').split(',');
  const hmis = argOf('--hmi', 'ID7,ID8').split(',');
  const only = argOf('--walks', '').split(',').filter(Boolean);
  const browser = findBrowser();
  if (!browser) throw new Error('no Edge or Chrome found (set EMX_BROWSER)');
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'emx-preview-'));
  const profile = path.join(work, 'profile');
  let overflow = 0, pictures = 0;
  const unpacked = [];
  try {
    for (const id of fs.readdirSync(appsDir).filter((d) => WALKS[d])) {
      const entry = buildApp(path.join(appsDir, id), path.join(work, 'built'));
      const tgz = path.join(work, 'built', entry.artifact.name);
      for (const hmi of hmis) {
        for (const locale of locales) {
          for (const [label, steps] of WALKS[id].filter((w) => !only.length || only.some((o) => w[0].startsWith(o)))) {
            const dir = unpack(tgz);
            unpacked.push(dir);
            const iconFile = fs.readdirSync(path.join(dir, 'rhmiData', 'variantGroups', 'Common', 'images')).find((f) => f.endsWith('.png'));
            const iconData = 'data:image/png;base64,' + fs.readFileSync(path.join(dir, 'rhmiData', 'variantGroups', 'Common', 'images', iconFile)).toString('base64');
            const how = WALKS[id].find((w) => w[0] === label)[2] ?? {};
            const hu = await startApp(dir, { hmi, locale, vin: 'vin' in how ? how.vin : 'WBA5R1C50KAJ12345', car: how.car ? new FakeCar() : undefined });
            if (how.vin === null) await new Promise((r) => setTimeout(r, 400));
            await new Promise((r) => setTimeout(r, 40));
            const screen = await walk(hu, steps);
            if (!screen) throw new Error(`${id} ${label}: no screen open`);
            const appTitle = hu.cellText({ type: 'StringId', value: hu.hu.entry.textId });
            for (const [width, height] of SIZES) {
              const name = `${id}_${hmi}_${locale}_${label}_${width}x${height}`;
              const html = path.join(work, name + '.html');
              fs.writeFileSync(html, pageFor(screen, { width, height, iconData, hmi, appTitle }));
              const n = shoot(browser, html, path.join(out, name + '.png'), width, height, profile);
              pictures++;
              if (n !== 0) { overflow += Math.max(n, 1); console.log(`OVERFLOW ${n}  ${name}`); }
            }
          }
        }
      }
    }
  } finally {
    fs.rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
    for (const d of unpacked) fs.rmSync(path.basename(d) === 'package' ? path.dirname(d) : d, { recursive: true, force: true });
  }
  console.log(`${pictures} pictures in ${out}; overflow ${overflow}`);
  process.exitCode = overflow ? 1 : 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((e) => { console.error(e.message); process.exitCode = 2; });
}
