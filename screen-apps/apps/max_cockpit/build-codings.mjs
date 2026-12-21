#!/usr/bin/env node
// Builds data/codings.json for the coding list app from our own website's coding list pages (esysmax.com/bmw-<chassis>-
// coding-list): each page's table of popular changes, the usual module and the note. English, plain ASCII for the car.
//
//   node build-data.mjs [--site <esysmax-website folder>]
//
// codings.json: { models: [{ id, name, page, changes: [{ name, module, note }] }] }, newest chassis first.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const argOf = (name, fallback) => { const i = process.argv.indexOf(name); return i >= 0 ? process.argv[i + 1] : fallback; };

/** The pages we read, in the order the car shows them: G series first (their cars have the iDrive 7 and 8 screens). */
export const MODELS = [
  ['g20', '3 Series (G20 / G21)', 'bmw-g20-coding-list'],
  ['g30', '5 Series (G30 / G31)', 'bmw-g30-coding-list'],
  ['g01', 'X3 (G01)', 'bmw-g01-coding-list'],
  ['g05', 'X5 (G05)', 'bmw-g05-coding-list'],
  ['f30', '3 Series (F30 / F31)', 'bmw-f30-coding-list'],
  ['f10', '5 Series (F10 / F11)', 'bmw-f10-coding-list'],
  ['f20', '1 Series (F20 / F21)', 'bmw-f20-coding-list'],
  ['f48', 'X1 (F48)', 'bmw-f48-coding-list'],
  ['f25', 'X3 (F25)', 'bmw-f25-coding-list'],
  ['f15', 'X5 (F15)', 'bmw-f15-coding-list'],
  ['f01', '7 Series (F01 / F02)', 'bmw-f01-coding-list'],
  ['f56', 'MINI (F56)', 'mini-f56-coding-list'],
];

const ENTITIES = { '&amp;': '&', '&lt;': '<', '&gt;': '>', '&quot;': '"', '&#39;': "'", '&nbsp;': ' ', '&ndash;': '-', '&mdash;': '-', '&rsquo;': "'", '&lsquo;': "'" };
const FOLD = { ' ': ' ', '–': '-', '—': '-', '‘': "'", '’': "'", '“': '"', '”': '"', '°': ' deg', '…': '...', '×': 'x' };

/** Text of an HTML cell as plain ASCII for the car's Text cells. */
export function cellText(html) {
  return html.replace(/<[^>]*>/g, ' ').replace(/&[a-z#0-9]+;/gi, (e) => ENTITIES[e] ?? ' ')
    .replace(/[^\x20-\x7e]/g, (c) => FOLD[c] ?? '').replace(/\s+/g, ' ').trim();
}

/**
 * A module list short enough for the car's narrow value column: "HU_NBT, HU_NBT_EVO, HU_CIC" -> "HU_NBT, NBT_EVO, CIC"
 * (a prefix every name shares is written once).
 */
export function shortModules(text) {
  const names = text.split(',').map((n) => n.trim());
  const prefix = /^([A-Z0-9]+_)/.exec(names[0])?.[1];
  if (names.length < 2 || !prefix || !names.every((n) => n.startsWith(prefix))) return text;
  return names.map((n, i) => (i ? n.slice(prefix.length) : n)).join(', ');
}

/**
 * Notes the car says more plainly than the website table (the page's short cell read wrong on its own: "a shorter
 * chime is the safer choice" sounded as if a shorter chime were safer).
 */
export const NOTE_FIX = {
  'A safety warning: a shorter chime is the safer choice.': 'Safety: a shorter chime is safer than turning it off.',
};

/** The changes table of one coding list page. */
export function changesOf(html) {
  const body = /<tbody>([\s\S]*?)<\/tbody>/.exec(html);
  if (!body) return [];
  const rows = [];
  for (const tr of body[1].match(/<tr>[\s\S]*?<\/tr>/g) ?? []) {
    const cells = [...tr.matchAll(/<td[^>]*>([\s\S]*?)<\/td>/g)].map((m) => cellText(m[1]));
    if (cells.length >= 2 && cells[0]) rows.push({ name: cells[0], module: shortModules(cells[1] ?? ''), note: NOTE_FIX[cells[2]] ?? cells[2] ?? '' });
  }
  return rows;
}

export function buildData(site) {
  const models = MODELS.map(([id, name, page]) => {
    const changes = changesOf(fs.readFileSync(path.join(site, page + '.html'), 'utf8'));
    if (!changes.length) throw new Error(page + ': no changes table');
    return { id, name, page: 'esysmax.com/' + page, changes };
  });
  return { models };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const site = argOf('--site', path.join(os.homedir(), 'projects', 'esysmax', 'esysmax-website'));
  const data = buildData(site);
  fs.mkdirSync(path.join(HERE, 'data'), { recursive: true });
  fs.writeFileSync(path.join(HERE, 'data', 'codings.json'), JSON.stringify(data, null, 1) + '\n');
  const all = data.models.flatMap((m) => m.changes);
  console.log(`codings.json: ${data.models.length} models, ${all.length} changes, most ${Math.max(...data.models.map((m) => m.changes.length))} per model`);
}
