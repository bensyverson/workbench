// A palette PNG from pixels, compressed with the platform's CompressionStream, a global in Node and in browsers.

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

/** @param {Uint8Array} data @returns {Promise<Uint8Array>} a zlib stream */
async function deflated(data) {
  const stream = new Blob([/** @type {BlobPart} */ (data)]).stream().pipeThrough(new CompressionStream("deflate"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

/**
 * @param {{ width: number, height: number, pixels: Uint8Array, palette: readonly (readonly number[])[] }} image  one palette index a pixel
 * @returns {Promise<Uint8Array>}
 */
export async function png({ width, height, pixels, palette }) {
  // Each row after a filter byte of 0, for no filter.
  const raw = new Uint8Array((width + 1) * height);
  for (let y = 0; y < height; y++) raw.set(pixels.subarray(y * width, (y + 1) * width), y * (width + 1) + 1);
  return concat([
    Uint8Array.of(137, 80, 78, 71, 13, 10, 26, 10),
    chunk("IHDR", Uint8Array.from([...be32(width), ...be32(height), 8, 3, 0, 0, 0])),
    chunk("PLTE", Uint8Array.from(palette.flat())),
    chunk("IDAT", await deflated(raw)),
    chunk("IEND", new Uint8Array()),
  ]);
}
