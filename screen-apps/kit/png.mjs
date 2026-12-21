// A small RGBA PNG writer (own code, no dependencies) and the app tile icons, drawn here so every app has one.
import zlib from 'node:zlib';

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(bytes) {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC_TABLE[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
}

/** rgba: Uint8Array of width*height*4. */
export function png(width, height, rgba) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (width * 4 + 1)] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * width * 4, width * 4).copy(raw, y * (width * 4 + 1) + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; ihdr[9] = 6; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

function hex(color) {
  const n = parseInt(color.replace('#', ''), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function segmentDistance(px, py, ax, ay, bx, by) {
  const dx = bx - ax, dy = by - ay;
  const t = Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy));
}

/**
 * The tile icon (MAX Cockpit look): a rounded graphite square with a soft top-to-bottom gradient and a thin light top
 * edge, an accent gauge arc open at the bottom, and the app's white mark drawn as round-capped strokes on a 0..1 grid
 * (lines: [[x1, y1, x2, y2], ...]). stripes (optional, our own colours, never a car maker's): slanted bands under the
 * arc and the mark, e.g. ['#E07A2F', '#F2B33D', '#FAFAFA']. Anti-aliased by coverage, 4x4 samples a pixel.
 */
export const BRAND_ACCENT = '#E07A2F';

export function icon({ size = 140, accent = BRAND_ACCENT, lines, stripes = null }) {
  const A = hex(accent);
  const TOP = hex('#2a2e35'), BOTTOM = hex('#0d0f12'), EDGE = hex('#4a505a'), MARK = [250, 250, 250];
  const out = new Uint8Array(size * size * 4);
  const r = size * 0.22, stroke = size * 0.085, arcR = size * 0.4, arcW = size * 0.028;
  const c = size / 2;
  const bands = (stripes ?? []).map(hex), bandW = size * 0.075, bandGap = size * 0.03;
  const slant = (25 * Math.PI) / 180, cs = Math.cos(slant), sn = Math.sin(slant);
  const bandOf = (px, py) => {
    // across the bands, centred on the tile; -1 when between or outside them
    const u = (px - c) * cs + (py - c) * sn + size * 0.16 + (bands.length * (bandW + bandGap) - bandGap) / 2;
    const k = Math.floor(u / (bandW + bandGap));
    return k >= 0 && k < bands.length && u - k * (bandW + bandGap) < bandW ? k : -1;
  };
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let cover = 0, arc = 0, mark = 0, edge = 0;
      const band = bands.map(() => 0);
      for (let sy = 0; sy < 4; sy++) {
        for (let sx = 0; sx < 4; sx++) {
          const px = x + (sx + 0.5) / 4, py = y + (sy + 0.5) / 4;
          const qx = Math.max(r - px, 0, px - (size - r)), qy = Math.max(r - py, 0, py - (size - r));
          const outside = Math.hypot(qx, qy);
          if (outside > r) continue;
          cover++;
          // a thin lighter rim on the upper half only: light from above
          if (outside > r - size * 0.012 && py < size * 0.5) edge++;
          const b = bands.length ? bandOf(px, py) : -1;
          if (b >= 0) band[b]++;
          // gauge arc: a ring with a 90 degree gap at the bottom
          const d = Math.hypot(px - c, py - c);
          const angle = Math.atan2(py - c, px - c) * 180 / Math.PI; // 90 = straight down
          if (Math.abs(d - arcR) < arcW && Math.abs(angle - 90) > 45) arc++;
          for (const [x1, y1, x2, y2] of lines) {
            if (segmentDistance(px / size, py / size, x1, y1, x2, y2) * size < stroke / 2) { mark++; break; }
          }
        }
      }
      if (!cover) continue;
      const i = (y * size + x) * 4;
      const t = y / (size - 1);
      let col = [0, 1, 2].map((k) => TOP[k] * (1 - t) + BOTTOM[k] * t);
      const blend = (to, amount) => { col = col.map((v, k) => v * (1 - amount) + to[k] * amount); };
      blend(EDGE, (edge / 16) * 0.7);
      bands.forEach((colour, k) => blend(colour, (band[k] / 16) * 0.9));
      blend(A, arc / 16);
      blend(MARK, mark / 16);
      out[i] = Math.round(col[0]);
      out[i + 1] = Math.round(col[1]);
      out[i + 2] = Math.round(col[2]);
      out[i + 3] = Math.round((cover / 16) * 255);
    }
  }
  return png(size, size, out);
}
