// A palette PNG from pixels, with no imports: stored (uncompressed) deflate, or the platform's own
// CompressionStream, a global in Node and in browsers. Spike code.

const CRC = Uint32Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

/** @param {Uint8Array} bytes */
function crc32(bytes) {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC[(c ^ b) & 255] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

const be32 = (/** @type {number} */ n) => [n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255];

/** @param {Uint8Array[]} parts */
function concat(parts) {
  const out = new Uint8Array(parts.reduce((a, p) => a + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
}

/** @param {string} type @param {Uint8Array} data */
function chunk(type, data) {
  const body = concat([Uint8Array.from(type, (c) => c.charCodeAt(0)), data]);
  return concat([Uint8Array.from(be32(data.length)), body, Uint8Array.from(be32(crc32(body)))]);
}

/** A zlib stream that does not compress. @param {Uint8Array} data */
function stored(data) {
  /** @type {Uint8Array[]} */
  const parts = [Uint8Array.of(0x78, 0x01)];
  for (let at = 0; at < data.length; at += 65535) {
    const block = data.subarray(at, at + 65535);
    const last = at + 65535 >= data.length ? 1 : 0;
    parts.push(Uint8Array.of(last, block.length & 255, block.length >> 8, ~block.length & 255, (~block.length >> 8) & 255), block);
  }
  let a = 1, b = 0;
  for (const byte of data) { a = (a + byte) % 65521; b = (b + a) % 65521; }
  parts.push(Uint8Array.from(be32(((b << 16) | a) >>> 0)));
  return concat(parts);
}

/** @param {Uint8Array} data */
export async function deflated(data) {
  const stream = new Blob([/** @type {BlobPart} */ (data)]).stream().pipeThrough(new CompressionStream("deflate"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

/**
 * @typedef {{ width: number, height: number, pixels: Uint8Array, palette: Array<[number, number, number]> }} Image  one palette index per pixel
 */

/** @param {Image} image */
export function scanlines({ width, height, pixels }) {
  const raw = new Uint8Array((width + 1) * height);
  for (let y = 0; y < height; y++) raw.set(pixels.subarray(y * width, (y + 1) * width), y * (width + 1) + 1);
  return raw;
}

/**
 * @param {Image} image
 * @param {Uint8Array} [zlib]  the scanlines already compressed; stored blocks without it
 */
export function png(image, zlib = stored(scanlines(image))) {
  return concat([
    Uint8Array.of(137, 80, 78, 71, 13, 10, 26, 10),
    chunk("IHDR", Uint8Array.from([...be32(image.width), ...be32(image.height), 8, 3, 0, 0, 0])),
    chunk("PLTE", Uint8Array.from(image.palette.flat())),
    chunk("IDAT", zlib),
    chunk("IEND", new Uint8Array()),
  ]);
}
