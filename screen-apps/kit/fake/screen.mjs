#!/usr/bin/env node
// Fake car screen for MAX Screen apps: runs a built package on the fake head unit and shows its screens as text.
//
//   node kit/fake/screen.mjs dist/max_cockpit@0.6.0.tgz [--hmi ID8] [--locale de_DE] [--vin WBA...] [--press goCar,back,...]
//
// Without --press it is interactive: type a button's name (or its number) to press it, "b" to go back, "q" to quit.
import path from 'node:path';
import readline from 'node:readline';
import { fileURLToPath } from 'node:url';
import { startApp, unpack } from './head-unit.mjs';

function argOf(args, name, fallback) {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : fallback;
}

async function main(args) {
  const file = args.find((a) => a.endsWith('.tgz'));
  if (!file) { console.log('usage: node kit/fake/screen.mjs <app.tgz> [--hmi ID7|ID8] [--locale en_GB] [--vin VIN] [--press a,b]'); return; }
  const hu = await startApp(unpack(path.resolve(file)), {
    hmi: argOf(args, '--hmi', 'ID7'), locale: argOf(args, '--locale', 'en_GB'), vin: argOf(args, '--vin', 'WBA5R1C05LFH12345'),
  });
  await hu.tapTile();
  const show = () => {
    console.log(hu.render());
    const buttons = hu.screen()?.items.filter((i) => i.button) ?? [];
    return buttons;
  };
  const press = argOf(args, '--press', null);
  if (press) {
    show();
    for (const step of press.split(',')) {
      if (step === 'back') await hu.back(); else await hu.press(step);
      console.log('\n> ' + step);
      show();
    }
    return;
  }
  const rl = readline.createInterface({ input: process.stdin, output: process.stdout });
  for (;;) {
    const buttons = show();
    buttons.forEach((b, i) => console.log('  ' + (i + 1) + ') ' + b.name));
    const answer = (await new Promise((r) => rl.question('press (number/name, b = back, q = quit): ', r))).trim();
    if (answer === 'q') break;
    if (answer === 'b') { await hu.back(); continue; }
    const pick = buttons[Number(answer) - 1]?.name ?? answer;
    try { await hu.press(pick); } catch (e) { console.log(e.message); }
  }
  rl.close();
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main(process.argv.slice(2));
