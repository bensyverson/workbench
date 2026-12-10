#!/usr/bin/env node
// The `png` package's reference PNGs and the programs that check them (bench/tests/png/).
//
//   node scripts/png-fixtures/make.mjs fixtures      write bench/tests/png/fixtures/ and bench/tests/png/fixtures.bench
//   node scripts/png-fixtures/make.mjs big <dir>     write <dir>/photo.png (1024x1024 RGB, mixed filters),
//                                                    <dir>/noise.png (1024x1024 RGBA, noisy, Paeth) and <dir>/big.bench,
//                                                    the timing runs (bench/packages/png/README.md)
//
// Every file is made here with Node's zlib and a PNG writer of this script's own (the "reference"
// encoder), so the Bench decoder is checked against bytes it did not produce; each `.rgba` is the
// expected pixels, computed from the PNG specification's rules independently of the Bench code.
import { crc32, deflateSync, constants } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const testDir = join(here, '..', '..', 'bench', 'tests', 'png');
const W = 13;
const H = 9;

/** @param {number} x @param {number} y @returns {number[]} an RGBA pixel of the test picture */
function pixel(x, y) {
  return [(x * 19 + y * 7) & 255, (x * 5 + y * 23 + 40) & 255, ((x % 4) * y * 3 + 17) & 255, ((x % 3) * 40 + y * 13 + 90) & 255];
}

/** @param {number} n @returns {Buffer} */
function be32(n) {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n >>> 0);
  return b;
}

/** @param {string} type @param {Buffer} data @returns {Buffer} */
function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type, 'latin1'), data]);
  return Buffer.concat([be32(data.length), body, be32(crc32(body))]);
}

const paeth = (/** @type {number} */ a, /** @type {number} */ b, /** @type {number} */ c) => {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
};

/** Filters one row with filter type `ft`: the forward direction of the five PNG filters. */
function filterRow(/** @type {number} */ ft, /** @type {Buffer} */ row, /** @type {Buffer} */ prev, /** @type {number} */ bpp) {
  const out = Buffer.alloc(row.length + 1);
  out[0] = ft;
  for (let i = 0; i < row.length; i++) {
    const a = i >= bpp ? row[i - bpp] : 0;
    const b = prev[i];
    const c = i >= bpp ? prev[i - bpp] : 0;
    const predicted = [0, a, b, (a + b) >> 1, paeth(a, b, c)][ft];
    out[i + 1] = (row[i] - predicted) & 255;
  }
  return out;
}

/**
 * @typedef {{ colorType: number, depth: number, width: number, height: number, rows: Buffer[],
 *   palette?: number[][], trns?: Buffer, rgba: Buffer }} Picture
 */

/** Packs samples (each below 2^depth, depth 1 to 8) into a row, most significant bit first. */
function packSamples(/** @type {number[]} */ samples, /** @type {number} */ depth) {
  const row = Buffer.alloc(Math.ceil((samples.length * depth) / 8));
  samples.forEach((s, i) => {
    const bit = i * depth;
    row[bit >> 3] |= s << (8 - depth - (bit & 7));
  });
  return row;
}

/** A picture of one color type and depth, with its expected RGBA bytes. @returns {Picture} */
function picture(/** @type {number} */ colorType, /** @type {number} */ depth, /** @type {string[]} */ extras = []) {
  const max = (1 << Math.min(depth, 8)) - 1;
  const rows = [];
  const rgba = Buffer.alloc(W * H * 4);
  /** @type {number[][] | undefined} */
  let palette;
  /** @type {Buffer | undefined} */
  let trns;
  if (colorType === 3) {
    palette = Array.from({ length: max + 1 }, (_, i) => [(i * 67 + 11) & 255, (i * 29 + 200) & 255, (i * 101 + 5) & 255]);
    if (extras.includes('trns')) trns = Buffer.from(Array.from({ length: Math.min(3, max + 1) }, (_, i) => [0, 128, 77][i]));
  }
  // A transparent color for the key forms: the picture's pixel at (2, 3), taken at the picture's own depth.
  const sample = (/** @type {number} */ v) => (depth === 16 ? v * 257 : v >> (8 - depth));
  const key = pixel(2, 3);
  for (let y = 0; y < H; y++) {
    /** @type {number[]} */
    const samples = [];
    for (let x = 0; x < W; x++) {
      const [r, g, b, a] = pixel(x, y);
      const o = (y * W + x) * 4;
      /** @param {number[]} px */
      const put = (px) => px.forEach((v, k) => (rgba[o + k] = v));
      const to8 = (/** @type {number} */ s) => (depth === 16 ? s >> 8 : Math.round((s * 255) / max));
      const isKey = extras.includes('key');
      if (colorType === 0) {
        const s = sample(g);
        samples.push(s);
        const v = to8(s);
        put([v, v, v, isKey && s === sample(key[1]) ? 0 : 255]);
      } else if (colorType === 2) {
        const s = [sample(r), sample(g), sample(b)];
        samples.push(...s);
        put([to8(s[0]), to8(s[1]), to8(s[2]), isKey && s.every((v, k) => v === sample(key[k])) ? 0 : 255]);
      } else if (colorType === 3) {
        const i = (x + y * 3) % (max + 1);
        samples.push(i);
        const [pr, pg, pb] = /** @type {number[][]} */ (palette)[i];
        put([pr, pg, pb, trns && i < trns.length ? trns[i] : 255]);
      } else if (colorType === 4) {
        const s = [sample(g), sample(a)];
        samples.push(...s);
        put([to8(s[0]), to8(s[0]), to8(s[0]), to8(s[1])]);
      } else {
        const s = [sample(r), sample(g), sample(b), sample(a)];
        samples.push(...s);
        put(s.map(to8));
      }
    }
    if (depth === 16) {
      // The low byte is something else than the high byte, so a decoder that ignores it is caught.
      const row = Buffer.alloc(samples.length * 2);
      samples.forEach((s, i) => row.writeUInt16BE(s, i * 2));
      rows.push(row);
    } else {
      rows.push(depth === 8 ? Buffer.from(samples) : packSamples(samples, depth));
    }
  }
  if (extras.includes('key')) {
    const s = colorType === 0 ? sample(key[1]) : null;
    trns = Buffer.alloc(colorType === 0 ? 2 : 6);
    if (colorType === 0) trns.writeUInt16BE(/** @type {number} */ (s), 0);
    else [key[0], key[1], key[2]].forEach((v, k) => /** @type {Buffer} */ (trns).writeUInt16BE(sample(v), k * 2));
  }
  return { colorType, depth, width: W, height: H, rows, palette, trns, rgba };
}

/** A zlib stream of one fixed-Huffman block that holds every byte as a literal (zlib itself writes a stored block for data this small). */
function fixedLiterals(/** @type {Buffer} */ raw) {
  /** @type {number[]} */
  const bytes = [0x78, 0x01];
  let acc = 0;
  let n = 0;
  const bits = (/** @type {number} */ v, /** @type {number} */ len) => {
    acc |= v << n;
    n += len;
    while (n >= 8) {
      bytes.push(acc & 255);
      acc >>>= 8;
      n -= 8;
    }
  };
  // A Huffman code is packed most significant bit first, into a stream that fills each byte from the bottom.
  const code = (/** @type {number} */ c, /** @type {number} */ len) => {
    let r = 0;
    for (let i = 0; i < len; i++) r |= ((c >> i) & 1) << (len - 1 - i);
    bits(r, len);
  };
  bits(1, 1); // BFINAL
  bits(1, 2); // BTYPE 01: fixed codes
  for (const b of raw) (b < 144 ? code(0x30 + b, 8) : code(0x190 + b - 144, 9));
  code(0, 7); // end of block
  if (n > 0) bytes.push(acc & 255);
  let a = 1;
  let d = 0;
  for (const b of raw) {
    a = (a + b) % 65521;
    d = (d + a) % 65521;
  }
  return Buffer.concat([Buffer.from(bytes), be32(((d << 16) | a) >>> 0)]);
}

/**
 * The PNG bytes of a picture. `filters` is the filter type of each row (cycled), `mode` the deflate
 * kind: `stored`, `fixed` (zlib's fixed Huffman codes) or `dynamic`; `idats` splits the data
 * stream over that many IDAT chunks.
 */
function encodePng(/** @type {Picture} */ p, /** @type {number[]} */ filters, /** @type {string} */ mode, idats = 1) {
  const bits = p.depth * { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[/** @type {0} */ (p.colorType)];
  const bpp = Math.max(1, bits >> 3);
  let prev = Buffer.alloc(p.rows[0].length);
  const raw = Buffer.concat(
    p.rows.map((row, y) => {
      const out = filterRow(filters[y % filters.length], row, prev, bpp);
      prev = row;
      return out;
    }),
  );
  const options = mode === 'stored' ? { level: 0 } : mode === 'fixed' ? { strategy: constants.Z_FIXED } : { level: 9 };
  let z = deflateSync(raw, options);
  if (mode === 'fixed' && ((z[2] >> 1) & 3) === 0) z = fixedLiterals(raw);
  const kind = (z[2] >> 1) & 3; // the first block's BTYPE: 0 stored, 1 fixed, 2 dynamic
  const want = { stored: 0, fixed: 1, dynamic: 2 }[/** @type {'stored'} */ (mode)];
  if (kind !== want) throw new Error(`${mode}: zlib wrote block type ${kind}`);
  const ihdr = Buffer.concat([be32(p.width), be32(p.height), Buffer.from([p.depth, p.colorType, 0, 0, 0])]);
  const parts = [Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr)];
  if (p.palette) parts.push(chunk('PLTE', Buffer.from(p.palette.flat())));
  if (p.trns) parts.push(chunk('tRNS', p.trns));
  const size = Math.ceil(z.length / idats);
  for (let at = 0; at < z.length; at += size) parts.push(chunk('IDAT', z.subarray(at, at + size)));
  parts.push(chunk('IEND', Buffer.alloc(0)));
  return Buffer.concat(parts);
}

/** @typedef {{ name: string, colorType: number, depth: number, filters: number[], mode: string, idats?: number, extras?: string[] }} Case */
/** @type {Case[]} */
const CYCLE = [0, 1, 2, 3, 4];
const CASES = [
  // Every color type and depth, with the five filters cycling down the rows.
  ...[1, 2, 4, 8, 16].map((d) => ({ name: `gray${d}`, colorType: 0, depth: d, filters: CYCLE, mode: 'fixed' })),
  ...[8, 16].map((d) => ({ name: `rgb${d}`, colorType: 2, depth: d, filters: CYCLE, mode: 'fixed' })),
  ...[1, 2, 4, 8].map((d) => ({ name: `pal${d}`, colorType: 3, depth: d, filters: CYCLE, mode: 'fixed' })),
  ...[8, 16].map((d) => ({ name: `graya${d}`, colorType: 4, depth: d, filters: CYCLE, mode: 'fixed' })),
  ...[8, 16].map((d) => ({ name: `rgba${d}`, colorType: 6, depth: d, filters: CYCLE, mode: 'fixed' })),
  // Transparency: a palette's tRNS alphas, and the color key of a gray and an RGB image.
  { name: 'pal4-trns', colorType: 3, depth: 4, filters: CYCLE, mode: 'fixed', extras: ['trns'] },
  { name: 'gray8-key', colorType: 0, depth: 8, filters: [0], mode: 'fixed', extras: ['key'] },
  { name: 'rgb8-key', colorType: 2, depth: 8, filters: [0], mode: 'fixed', extras: ['key'] },
  // Each filter alone, on 3-byte pixels.
  ...CYCLE.map((f) => ({ name: `rgb8-filter${f}`, colorType: 2, depth: 8, filters: [f], mode: 'fixed' })),
  // Each kind of deflate block, and a data stream split over IDAT chunks.
  { name: 'rgba8-stored', colorType: 6, depth: 8, filters: [0], mode: 'stored' },
  { name: 'rgba8-split', colorType: 6, depth: 8, filters: CYCLE, mode: 'fixed', idats: 4 },
];

/** A larger picture, so zlib picks dynamic Huffman codes: a gradient with some texture. */
function bigPicture(/** @type {number} */ w, /** @type {number} */ h) {
  const rows = [];
  for (let y = 0; y < h; y++) {
    const row = Buffer.alloc(w * 3);
    for (let x = 0; x < w; x++) {
      const t = (x * 7 + y * 3 + ((x ^ y) & 15) * 5 + ((x * y) % 23)) & 255;
      row[x * 3] = t;
      row[x * 3 + 1] = (x * 255) / Math.max(1, w - 1);
      row[x * 3 + 2] = (y * 255) / Math.max(1, h - 1);
    }
    rows.push(row);
  }
  const rgba = Buffer.alloc(w * h * 4);
  rows.forEach((row, y) => {
    for (let x = 0; x < w; x++) {
      row.copy(rgba, (y * w + x) * 4, x * 3, x * 3 + 3);
      rgba[(y * w + x) * 4 + 3] = 255;
    }
  });
  return /** @type {Picture} */ ({ colorType: 2, depth: 8, width: w, height: h, rows, rgba });
}

function writeFixtures() {
  const dir = join(testDir, 'fixtures');
  mkdirSync(dir, { recursive: true });
  /** @type {{ name: string, w: number, h: number }[]} */
  const made = [];
  const put = (/** @type {string} */ name, /** @type {Buffer} */ png, /** @type {Picture} */ p) => {
    writeFileSync(join(dir, `${name}.png`), png);
    writeFileSync(join(dir, `${name}.rgba`), p.rgba);
    made.push({ name, w: p.width, h: p.height });
  };
  for (const c of CASES) {
    const p = picture(c.colorType, c.depth, c.extras ?? []);
    put(c.name, encodePng(p, c.filters, c.mode, c.idats ?? 1), p);
  }
  const big = bigPicture(96, 64);
  put('rgb8-dynamic', encodePng(big, CYCLE, 'dynamic'), big);
  const flat = bigPicture(96, 64);
  flat.rows = flat.rows.map((r) => Buffer.from(r.map((v) => v & 0xc0)));
  flat.rgba = Buffer.alloc(96 * 64 * 4);
  flat.rows.forEach((row, y) => {
    for (let x = 0; x < 96; x++) {
      row.copy(flat.rgba, (y * 96 + x) * 4, x * 3, x * 3 + 3);
      flat.rgba[(y * 96 + x) * 4 + 3] = 255;
    }
  });
  // Samples of 0 to 3 make the Paeth filter's ties (a + b = 2c) and the Average filter's odd sums
  // common, which a smooth picture rarely does.
  const small = bigPicture(24, 16);
  let seed = 7;
  small.rows = small.rows.map((r) => Buffer.from(r.map(() => ((seed = (Math.imul(seed, 1103515245) + 12345) >>> 0) >>> 16) & 3)));
  small.rgba = Buffer.alloc(24 * 16 * 4);
  small.rows.forEach((row, y) => {
    for (let x = 0; x < 24; x++) {
      row.copy(small.rgba, (y * 24 + x) * 4, x * 3, x * 3 + 3);
      small.rgba[(y * 24 + x) * 4 + 3] = 255;
    }
  });
  put('rgb8-paeth-ties', encodePng(small, [4], 'fixed'), small);
  put('rgb8-average-odd', encodePng(small, [3], 'fixed'), small);
  put('rgb8-fixed-matches', encodePng(flat, [2], 'fixed'), flat);
  writeFileSync(join(testDir, 'fixtures.bench'), fixturesBench(made));
  console.log(`wrote ${made.length} fixtures to ${dir}`);
}

/** The Bench file that names each fixture and checks one by name. */
function fixturesBench(/** @type {{ name: string, w: number, h: number }[]} */ made) {
  const id = (/** @type {string} */ n) => n.replace(/-/g, '_');
  const lines = [
    'bench 1',
    '// Generated by `node scripts/png-fixtures/make.mjs fixtures`: each reference PNG and its expected RGBA bytes.',
    '// The PNGs come from Node\'s zlib and the script\'s own writer, the `.rgba` files from the PNG',
    '// specification (scripts/png-fixtures/README.md); nothing here comes from the package under test.',
    '',
  ];
  for (const { name } of made) {
    lines.push(`file ${id(name)}_png: Bytes = "fixtures/${name}.png"`);
    lines.push(`file ${id(name)}_rgba: Bytes = "fixtures/${name}.rgba"`);
  }
  lines.push('', '/// The names `fixture` knows.', 'pub let NAMES: [String] = [');
  for (const { name } of made) lines.push(`  "${name}",`);
  lines.push(']', '', '/// A fixture by name: its PNG bytes, its width and height, and the RGBA bytes decoding it must give.');
  lines.push('pub fn fixture(name: String) -> (Bytes, int, int, Bytes) {', '  return match name {');
  for (const { name, w, h } of made) lines.push(`    "${name}" => (${id(name)}_png, ${w}, ${h}, ${id(name)}_rgba)`);
  lines.push('    _ => (Bytes(count: 0), 0, 0, Bytes(count: 0))', '  }', '}', '');
  return lines.join('\n');
}

/** A noisy RGBA picture, the worst case for a decoder: a gradient with four bits of seeded noise in every sample. */
function noisePicture(/** @type {number} */ w, /** @type {number} */ h) {
  let seed = 12345;
  const rows = [];
  for (let y = 0; y < h; y++) {
    const row = Buffer.alloc(w * 4);
    for (let i = 0; i < w * 4; i++) {
      seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
      row[i] = (((i >> 2) + y) & 0xf0) + ((seed >>> 16) & 15);
    }
    rows.push(row);
  }
  return /** @type {Picture} */ ({ colorType: 6, depth: 8, width: w, height: h, rows, rgba: Buffer.concat(rows) });
}

function writeBig(/** @type {string} */ dir) {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'photo.png'), encodePng(bigPicture(1024, 1024), CYCLE, 'dynamic'));
  writeFileSync(join(dir, 'noise.png'), encodePng(noisePicture(1024, 1024), [4], 'dynamic'));
  writeFileSync(
    join(dir, 'big.bench'),
    [
      'bench 1',
      '// The timing runs (bench/packages/png/README.md): decode a 1024x1024 picture, a textured RGB one and a',
      '// noisy RGBA one (the worst case). Made by `node scripts/png-fixtures/make.mjs big <dir>`.',
      'use png { decode, begin, advance, progress }',
      'file photo: Bytes = "photo.png"',
      'file noise: Bytes = "noise.png"',
      '',
      'fn decodePhoto() -> int fails {',
      '  let image = try decode(photo)',
      '  return image.width * image.height + int(image.rgba[0])',
      '}',
      '',
      'fn decodeNoise() -> int fails {',
      '  let image = try decode(noise)',
      '  return image.width * image.height + int(image.rgba[0])',
      '}',
      '',
      '/// `begin` and `calls` calls of `advance(work)`, on the noisy picture: the cost of one slice is the',
      '/// difference between two `calls`, and `calls: 0` is the cost of `begin` alone.',
      'fn sliceNoise(work: int, calls: int) -> f64 fails {',
      '  var d = try begin(noise)',
      '  for _ in 0 ..< calls {',
      '    try advance(&d, work)',
      '  }',
      '  return progress(d)',
      '}',
      '',
    ].join('\n'),
  );
  console.log(`wrote photo.png, noise.png and big.bench in ${dir}`);
}

const [mode, arg] = process.argv.slice(2);
if (mode === 'fixtures') writeFixtures();
else if (mode === 'big' && arg) writeBig(arg);
else {
  console.error('usage: make.mjs fixtures | make.mjs big <dir>');
  process.exit(2);
}
