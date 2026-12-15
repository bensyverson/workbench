// The sample picture of the photo-mac leg: a 480 by 320 RGB PNG (a sky gradient, a sun, a dark hill and some stripes, so
// brightness, contrast, blur and gray each change it), the same bytes every time.
// Usage: node gen-photo.js [<file>]      Prints to stdout without a file.
import { writeFileSync } from "node:fs";
import { deflateSync } from "node:zlib";

export const WIDTH = 480;
export const HEIGHT = 320;

const TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

/** @param {Buffer} b */
function crc32(b) {
  let c = 0xffffffff;
  for (const x of b) c = TABLE[(c ^ x) & 255] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** @param {string} type @param {Buffer} data */
function chunk(type, data) {
  const head = Buffer.alloc(4);
  head.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
  const tail = Buffer.alloc(4);
  tail.writeUInt32BE(crc32(body));
  return Buffer.concat([head, body, tail]);
}

/** @returns {Buffer} the PNG file */
export function samplePhoto() {
  const raw = Buffer.alloc((WIDTH * 3 + 1) * HEIGHT);
  for (let y = 0; y < HEIGHT; y++) {
    const row = y * (WIDTH * 3 + 1);
    raw[row] = 0;
    for (let x = 0; x < WIDTH; x++) {
      let r = 40 + Math.floor((90 * y) / HEIGHT);
      let g = 90 + Math.floor((110 * y) / HEIGHT);
      let b = 200 - Math.floor((60 * y) / HEIGHT);
      if ((x - 360) ** 2 + (y - 80) ** 2 < 40 * 40) [r, g, b] = [250, 220, 90];
      if (y > 210 + 30 * Math.sin(x / 55)) [r, g, b] = [30 + (x % 40), 70, 40];
      if (y > 120 && y < 200 && Math.floor(x / 12) % 2 === 0 && x < 200) [r, g, b] = [r + 40, g - 20, b - 30];
      const p = row + 1 + x * 3;
      raw[p] = r & 255;
      raw[p + 1] = g & 255;
      raw[p + 2] = b & 255;
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(WIDTH, 0);
  ihdr.writeUInt32BE(HEIGHT, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
}

if (process.argv[1] && import.meta.url === new URL(process.argv[1], "file:").href) {
  const out = process.argv[2];
  if (out) writeFileSync(out, samplePhoto());
  else process.stdout.write(samplePhoto());
}
