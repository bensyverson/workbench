// A small PNG reader for the macOS checks: 8-bit, not interlaced, gray, gray+alpha, RGB or RGBA (what the app's
// shot writes). Returns the size, the channel count and the pixels, rows top first, `channels` bytes each.
import { inflateSync } from "node:zlib";

const SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const CHANNELS = /** @type {Record<number, number>} */ ({ 0: 1, 2: 3, 4: 2, 6: 4 });

/**
 * @param {Buffer} buf
 * @returns {{ width: number, height: number, channels: number, data: Uint8Array }}
 */
export function decodePng(buf) {
  if (buf.length < 33 || !buf.subarray(0, 8).equals(SIGNATURE)) throw new Error("not a PNG: no signature");
  let width = 0;
  let height = 0;
  let channels = 0;
  /** @type {Buffer[]} */
  const idat = [];
  for (let at = 8; at + 8 <= buf.length; ) {
    const len = buf.readUInt32BE(at);
    const type = buf.toString("latin1", at + 4, at + 8);
    const body = buf.subarray(at + 8, at + 8 + len);
    if (type === "IHDR") {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      channels = CHANNELS[body[9]] ?? 0;
      if (body[8] !== 8 || !channels || body[12] !== 0) throw new Error(`PNG kind not read here (depth ${body[8]}, color ${body[9]}, interlace ${body[12]})`);
    } else if (type === "IDAT") idat.push(body);
    else if (type === "IEND") break;
    at += 12 + len;
  }
  if (!width || !height || !idat.length) throw new Error("PNG with no header or no pixels");
  const raw = inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  if (raw.length !== (stride + 1) * height) throw new Error(`PNG pixel data is ${raw.length} bytes, ${(stride + 1) * height} wanted`);
  const data = new Uint8Array(stride * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    for (let i = 0; i < stride; i++) {
      const x = raw[y * (stride + 1) + 1 + i];
      const a = i >= channels ? data[y * stride + i - channels] : 0;
      const b = y > 0 ? data[(y - 1) * stride + i] : 0;
      const c = y > 0 && i >= channels ? data[(y - 1) * stride + i - channels] : 0;
      let v;
      if (filter === 0) v = x;
      else if (filter === 1) v = x + a;
      else if (filter === 2) v = x + b;
      else if (filter === 3) v = x + ((a + b) >> 1);
      else if (filter === 4) {
        const p = a + b - c;
        const pa = Math.abs(p - a);
        const pb = Math.abs(p - b);
        const pc = Math.abs(p - c);
        v = x + (pa <= pb && pa <= pc ? a : pb <= pc ? b : c);
      } else throw new Error(`PNG filter ${filter} is not one`);
      data[y * stride + i] = v & 255;
    }
  }
  return { width, height, channels, data };
}

/**
 * The share of the pixels of a region (x0..x1, y0..y1) whose color differs from `other`'s region of the same size
 * (starting at ox0), as a number from 0 to 1; a color is its first three channels.
 * @param {{ width: number, channels: number, data: Uint8Array }} img
 * @param {[number, number, number, number]} a x0, y0, x1, y1
 * @param {number} ox0 the other region's left edge (same rows)
 */
export function differing(img, a, ox0) {
  const [x0, y0, x1, y1] = a;
  let diff = 0;
  let n = 0;
  for (let y = y0; y < y1; y++) {
    for (let x = x0; x < x1; x++) {
      const p = (y * img.width + x) * img.channels;
      const q = (y * img.width + (x - x0 + ox0)) * img.channels;
      const k = Math.min(3, img.channels);
      let same = true;
      for (let j = 0; j < k; j++) if (img.data[p + j] !== img.data[q + j]) same = false;
      if (!same) diff++;
      n++;
    }
  }
  return n ? diff / n : 0;
}

/**
 * How the colors of an image divide: the count of distinct colors and the share of the most common one.
 * @param {{ width: number, height: number, channels: number, data: Uint8Array }} img
 * @returns {{ colors: number, commonShare: number }}
 */
export function palette(img) {
  const k = Math.min(3, img.channels);
  const seen = new Map();
  for (let i = 0; i < img.width * img.height; i++) {
    let key = 0;
    for (let j = 0; j < k; j++) key = key * 256 + img.data[i * img.channels + j];
    seen.set(key, (seen.get(key) ?? 0) + 1);
  }
  return { colors: seen.size, commonShare: Math.max(...seen.values()) / (img.width * img.height) };
}
