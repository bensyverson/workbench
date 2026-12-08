// node scripts/lens-bench-shots/shrink.mjs <in.png> <out.png> [x y w h]
// Crops (optional) and re-encodes a sleepy screenshot as an 8-bit palette PNG of at most 216 colors (6 levels a
// channel), which is a few dozen KB for a page of flat panels and text. No dependency: node:zlib only.
import { readFileSync, writeFileSync } from "node:fs";
import { crc32, deflateSync, inflateSync } from "node:zlib";

const [src, dst, ...box] = process.argv.slice(2);
if (!src || !dst) {
  console.error("usage: node scripts/lens-bench-shots/shrink.mjs <in.png> <out.png> [x y w h]");
  process.exit(2);
}
const buf = readFileSync(src);
let pos = 8;
let width = 0;
let height = 0;
let channels = 0;
const idat = [];
while (pos < buf.length) {
  const len = buf.readUInt32BE(pos);
  const type = buf.toString("ascii", pos + 4, pos + 8);
  const body = buf.subarray(pos + 8, pos + 8 + len);
  if (type === "IHDR") {
    width = body.readUInt32BE(0);
    height = body.readUInt32BE(4);
    if (body[8] !== 8 || body[12] !== 0) throw new Error("only 8-bit non-interlaced PNGs");
    channels = { 2: 3, 6: 4 }[body[9]];
    if (!channels) throw new Error("only RGB or RGBA");
  } else if (type === "IDAT") idat.push(body);
  pos += 12 + len;
}
const raw = inflateSync(Buffer.concat(idat));
const stride = width * channels;
const px = Buffer.alloc(stride * height);
for (let y = 0; y < height; y++) {
  const f = raw[y * (stride + 1)];
  for (let i = 0; i < stride; i++) {
    const v = raw[y * (stride + 1) + 1 + i];
    const a = i >= channels ? px[y * stride + i - channels] : 0;
    const b = y ? px[(y - 1) * stride + i] : 0;
    const c = i >= channels && y ? px[(y - 1) * stride + i - channels] : 0;
    let p = 0;
    if (f === 1) p = a;
    else if (f === 2) p = b;
    else if (f === 3) p = (a + b) >> 1;
    else if (f === 4) {
      const pa = Math.abs(b - c);
      const pb = Math.abs(a - c);
      const pc = Math.abs(a + b - 2 * c);
      p = pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
    }
    px[y * stride + i] = (v + p) & 255;
  }
}
const [bx, by, bw, bh] = box.length === 4 ? box.map(Number) : [0, 0, width, height];
const rows = [];
for (let y = by; y < by + bh; y++) {
  const row = Buffer.alloc(1 + bw);
  for (let x = 0; x < bw; x++) {
    const o = y * stride + (bx + x) * channels;
    const q = (v) => Math.round(v / 51);
    row[1 + x] = q(px[o]) * 36 + q(px[o + 1]) * 6 + q(px[o + 2]);
  }
  rows.push(row);
}
const chunk = (type, body) => {
  const out = Buffer.alloc(12 + body.length);
  out.writeUInt32BE(body.length, 0);
  out.write(type, 4, "ascii");
  body.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + body.length)), 8 + body.length);
  return out;
};
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(bw, 0);
ihdr.writeUInt32BE(bh, 4);
ihdr[8] = 8;
ihdr[9] = 3;
const plte = Buffer.alloc(216 * 3);
for (let i = 0; i < 216; i++) {
  plte[i * 3] = Math.floor(i / 36) * 51;
  plte[i * 3 + 1] = (Math.floor(i / 6) % 6) * 51;
  plte[i * 3 + 2] = (i % 6) * 51;
}
writeFileSync(dst, Buffer.concat([
  Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
  chunk("IHDR", ihdr),
  chunk("PLTE", plte),
  chunk("IDAT", deflateSync(Buffer.concat(rows), { level: 9 })),
  chunk("IEND", Buffer.alloc(0)),
]));
