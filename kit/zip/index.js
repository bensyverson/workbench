// A store-only zip: the entries' bytes as they are, each behind a local header, then the central directory and the end
// record (PKWARE's APPNOTE, 4.3). Nothing is compressed, so there is no deflate here; there is no Zip64 either. Bytes in,
// bytes out: no DOM and no Node.

/** @typedef {{ name: string, bytes: Uint8Array }} ZipEntry  `name`: a relative path, `/` between folders */

const SIGNATURE = Object.freeze({ local: 0x04034b50, central: 0x02014b50, end: 0x06054b50 });
const SIZE = Object.freeze({ local: 30, central: 46, end: 22 });
/** Version 2.0: what folders in a name need. */
const VERSION = 20;
/** General purpose bit 11: the name is UTF-8. */
const UTF8_NAME = 1 << 11;
const STORED = 0;
/** 1980-01-01 00:00, the format's first moment, so the same entries make the same bytes. */
const DOS_TIME = 0;
const DOS_DATE = (1 << 5) | 1;
/** A field with every bit set means "see Zip64", so the largest value that is itself is one less. */
const MAX_U16 = 0xfffe;
const MAX_U32 = 0xfffffffe;
const MAX_NAME = 0xffff;

const CRC_TABLE = Uint32Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c;
});

/** CRC-32 as zip (and PNG) count it, unsigned. @param {Uint8Array} bytes */
export function crc32(bytes) {
  let c = 0xffffffff;
  for (let i = 0; i < bytes.length; i++) c = CRC_TABLE[(c ^ bytes[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** Whether a name stays inside the folder it is unzipped into, and names a file. @param {string} name */
const plain = (name) => !/[\\\0]/.test(name) && name.split("/").every((s) => s !== "" && s !== "." && s !== "..");

/**
 * One archive holding the entries, in order. Throws on a name that is not a plain relative path, a name given twice, and
 * anything past what a zip without Zip64 can count.
 * @param {readonly ZipEntry[]} entries
 * @returns {Uint8Array}
 */
export function zipStored(entries) {
  if (entries.length > MAX_U16) throw new RangeError(`too many entries for a zip: ${entries.length}, at most ${MAX_U16}`);
  const seen = new Set();
  let before = 0, directory = 0;
  const files = entries.map(({ name, bytes }) => {
    if (!plain(name)) throw new Error(`zip entry name ${JSON.stringify(name)} is not a relative path of a file`);
    if (seen.has(name)) throw new Error(`zip entry name ${JSON.stringify(name)} is given twice`);
    seen.add(name);
    const encoded = new TextEncoder().encode(name);
    if (encoded.length > MAX_NAME) throw new RangeError(`zip entry name too long: ${encoded.length} bytes, at most ${MAX_NAME}`);
    const at = before;
    before += SIZE.local + encoded.length + bytes.length;
    directory += SIZE.central + encoded.length;
    return { name: encoded, bytes, at, crc: crc32(bytes) };
  });
  if (before > MAX_U32 || directory > MAX_U32) throw new RangeError("too large for a zip without Zip64: 4 GB or more");

  const out = new Uint8Array(before + directory + SIZE.end);
  const view = new DataView(out.buffer);
  let at = 0;
  const u16 = (/** @type {number} */ v) => { view.setUint16(at, v, true); at += 2; };
  const u32 = (/** @type {number} */ v) => { view.setUint32(at, v, true); at += 4; };
  const put = (/** @type {Uint8Array} */ b) => { out.set(b, at); at += b.length; };
  /** What a local header and a directory record both say of a file. @param {typeof files[number]} f */
  const shared = (f) => {
    u16(VERSION); u16(UTF8_NAME); u16(STORED); u16(DOS_TIME); u16(DOS_DATE);
    u32(f.crc); u32(f.bytes.length); u32(f.bytes.length); u16(f.name.length); u16(0); // no extra field
  };
  for (const f of files) { u32(SIGNATURE.local); shared(f); put(f.name); put(f.bytes); }
  for (const f of files) {
    u32(SIGNATURE.central); u16(VERSION); shared(f);
    u16(0); u16(0); u16(0); u32(0); // no comment, disk 0, no internal or external attributes
    u32(f.at); put(f.name);
  }
  u32(SIGNATURE.end); u16(0); u16(0); u16(files.length); u16(files.length); u32(directory); u32(before); u16(0);
  return out;
}
