// Deterministic .tgz (POSIX ustar + gzip) for MAX Screen app packages: the same files give the same bytes, so the
// catalog's size and sha256 stay the same between builds. Our own writer: no dependencies.
import zlib from 'node:zlib';

/** Fixed time for every entry (2026-01-01 UTC): builds of the same files are byte-identical. */
export const MTIME = 1767225600;

function octal(value, width) {
  return value.toString(8).padStart(width - 1, '0') + '\0';
}

function header(name, size, type) {
  const block = Buffer.alloc(512, 0);
  const nameBytes = Buffer.from(name, 'utf8');
  if (nameBytes.length > 100) {
    // ustar: up to 155 bytes of prefix + 100 of name, split at a slash
    const cut = name.lastIndexOf('/', name.length - 1 - (type === '5' ? 1 : 0));
    const prefix = Buffer.from(name.slice(0, cut), 'utf8');
    const rest = Buffer.from(name.slice(cut + 1), 'utf8');
    if (cut < 0 || prefix.length > 155 || rest.length > 100) throw new Error('tar: name too long: ' + name);
    rest.copy(block, 0);
    prefix.copy(block, 345);
  } else {
    nameBytes.copy(block, 0);
  }
  block.write(octal(type === '5' ? 0o755 : 0o644, 8), 100, 'ascii');
  block.write(octal(0, 8), 108, 'ascii');
  block.write(octal(0, 8), 116, 'ascii');
  block.write(octal(size, 12), 124, 'ascii');
  block.write(octal(MTIME, 12), 136, 'ascii');
  block.fill(0x20, 148, 156); // checksum field counts as spaces
  block.write(type, 156, 'ascii');
  block.write('ustar\0', 257, 'ascii');
  block.write('00', 263, 'ascii');
  let sum = 0;
  for (const byte of block) sum += byte;
  block.write(octal(sum, 7) + ' ', 148, 'ascii');
  return block;
}

/**
 * files: [{ path: 'package/package.json', bytes: Buffer }]. Folders are added for every parent, all sorted by path,
 * so the archive is the same for the same files. Returns the gzipped tar.
 */
export function tgz(files) {
  const dirs = new Set();
  for (const f of files) {
    if (f.path.startsWith('/') || f.path.split('/').includes('..')) throw new Error('tar: bad path ' + f.path);
    const parts = f.path.split('/');
    for (let i = 1; i < parts.length; i++) dirs.add(parts.slice(0, i).join('/') + '/');
  }
  const entries = [...[...dirs].map((d) => ({ path: d, dir: true })), ...files]
    .sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
  const out = [];
  for (const e of entries) {
    if (e.dir) { out.push(header(e.path, 0, '5')); continue; }
    out.push(header(e.path, e.bytes.length, '0'), e.bytes);
    const pad = (512 - (e.bytes.length % 512)) % 512;
    if (pad) out.push(Buffer.alloc(pad, 0));
  }
  out.push(Buffer.alloc(1024, 0));
  // mtime 0 + level 9 keeps gzip itself deterministic
  return zlib.gzipSync(Buffer.concat(out), { level: 9 });
}

/** Reads a .tgz back: [{ path, bytes }] for files (tests, the fake car). */
export function untgz(buffer) {
  const tar = zlib.gunzipSync(buffer);
  const files = [];
  for (let at = 0; at + 512 <= tar.length;) {
    const block = tar.subarray(at, at + 512);
    if (block.every((b) => b === 0)) break;
    const str = (from, len) => block.subarray(from, from + len).toString('utf8').replace(/\0.*$/s, '');
    const name = (str(345, 155) ? str(345, 155) + '/' : '') + str(0, 100);
    const size = parseInt(str(124, 12).trim() || '0', 8);
    const type = str(156, 1) || '0';
    at += 512;
    if (type === '0') files.push({ path: name, bytes: Buffer.from(tar.subarray(at, at + size)) });
    at += Math.ceil(size / 512) * 512;
  }
  return files;
}
