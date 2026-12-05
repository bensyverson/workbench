// Goldens for crates/wb-package from kit/package (hashes, bundles) and kit/zip (the store-only writer).
import { hashText, contentKey, writeBundle } from "../../kit/package/index.js";
import { crc32, zipStored } from "../../kit/zip/index.js";

const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
const b64 = (/** @type {Uint8Array} */ b) => Buffer.from(b).toString("base64");
/** Bytes that are not UTF-8 (a lone 0xff, a truncated sequence), as a PNG or a font is. */
const noise = (/** @type {number} */ n) => Uint8Array.from({ length: n }, (_, i) => (i * 2654435761) >>> 24);

/** Content as the golden's `{ text }` or `{ base64 }`: the Rust side reads both itself. @param {string | Uint8Array} c */
const shown = (c) => (typeof c === "string" ? { text: c } : { base64: b64(c) });

const HASH_INPUTS = [
  ["empty", ""],
  ["abc", "abc"],
  ["non-ASCII text", "é—ß 日本語 \u{1f600}"],
  ["a byte order mark stays", "﻿{}"],
  ["bytes that are not UTF-8", Uint8Array.from([0xff, 0xfe, 0x00, 0x80, 0xc3])],
  ["4,096 bytes", noise(4096)],
];

/** @type {[string, Record<string, string>, string][]} */
const KEY_INPUTS = [
  ["empty files", {}, "{}"],
  ["two files", { "a.bench": "sha256-1", "b.bench": "sha256-2" }, '{"name":"x"}'],
  ["written in another order", { "b.bench": "sha256-2", "a.bench": "sha256-1" }, '{"name":"x"}'],
  ["manifest spacing counts", { "a.bench": "sha256-1" }, '{ "name":"x"}'],
  ["paths sort by UTF-16 unit", { "😀.bench": "sha256-1", "￿.bench": "sha256-2", "a/b.bench": "sha256-3", "A.bench": "sha256-4", "é.bench": "sha256-5" }, "{}"],
];

async function hashGolden() {
  const hashes = [];
  for (const [name, content] of HASH_INPUTS) hashes.push({ name, content: shown(content), hash: await hashText(content) });
  const keys = [];
  for (const [name, files, manifest] of KEY_INPUTS) keys.push({ name, files, manifest, key: await contentKey(files, manifest) });
  return { hashes, keys };
}

/** @typedef {[string, Uint8Array][]} Entries */
/** @type {[string, Entries][]} */
const ZIP_CASES = [
  ["no entries", []],
  ["one empty file", [["a.txt", new Uint8Array()]]],
  ["one stored entry", [["voice.wav", noise(3000)]]],
  ["folders, an empty file and a name outside ASCII", [["Face.ufo/metainfo.plist", enc("<plist/>")], ["Face.ufo/glyphs/empty.glif", new Uint8Array()], ["Face.ufo/glyphs/é—ß.glif", noise(10)]]],
  ["a package", [["wb-package.json", enc('{"name":"tiles"}\n')], ["tiles.bench", enc("pub language Tiles {}\n")], ["LICENSE", enc("MIT\n")]]],
  ["20,000 bytes", [["a.glyphs", enc("{ glyphs = (); }\n")], ["dir/b.wav", noise(20000)], ["dir/empty", new Uint8Array()]]],
  ["dots inside a name are the name's", [["..a/b..", enc("x")]]],
];

/** Each is refused by zipStored. */
/** @type {[string, Entries][]} */
const ZIP_REFUSED = [
  ["empty name", [["", enc("x")]]],
  ["absolute", [["/etc/x", enc("x")]]],
  ["parent", [["../x", enc("x")]]],
  ["parent inside", [["a/../x", enc("x")]]],
  ["empty part", [["a//x", enc("x")]]],
  ["trailing slash", [["a/", enc("x")]]],
  ["dot part", [["./x", enc("x")]]],
  ["backslash", [["a\\x", enc("x")]]],
  ["NUL", [["a\0b", enc("x")]]],
  ["a name twice", [["a", enc("x")], ["a", enc("x")]]],
  ["a name of 65,536 bytes", [["n".repeat(65536), enc("x")]]],
];

/** @param {Entries} entries */
const asZip = (entries) => entries.map(([name, bytes]) => ({ name, bytes }));
const entriesShown = (/** @type {Entries} */ entries) => entries.map(([name, bytes]) => ({ name, base64: b64(bytes) }));

function zipGolden() {
  return {
    crc32: [["empty", new Uint8Array()], ["check value", enc("123456789")], ["noise", noise(4096)]].map(([name, bytes]) => ({ name, base64: b64(/** @type {Uint8Array} */ (bytes)), crc32: crc32(/** @type {Uint8Array} */ (bytes)) })),
    zips: ZIP_CASES.map(([name, entries]) => ({ name, entries: entriesShown(entries), zip: b64(zipStored(asZip(entries))) })),
    refused: ZIP_REFUSED.map(([name, entries]) => {
      let threw = false;
      try { zipStored(asZip(entries)); } catch { threw = true; }
      if (!threw) throw new Error(`zip refusal case "${name}" was not refused`);
      return { name, entries: entriesShown(entries) };
    }),
  };
}

const BUNDLE_CASES = [
  ["no files", {}],
  ["text files, sorted by path", { "b.bench": "pub fn f() {}\n", "a/c.bench": "é\n", "wb-package.json": "{}" }],
  ["a binary file is base64", { "logo.png": Uint8Array.from([0x89, 0x50, 0x4e, 0x47, 0xff, 0x00]), "a.bench": "x" }],
  ["paths sort by UTF-16 unit", { "😀.txt": "1", "￿.txt": "2", "z.txt": "3", "A.txt": "4" }],
  ["escapes", { "q.txt": 'a"b\\c\n\t\u0001\u007f/ é' }],
];

function bundleGolden() {
  return BUNDLE_CASES.map(([name, files]) => ({
    name,
    files: Object.fromEntries(Object.entries(/** @type {Record<string, string | Uint8Array>} */ (files)).map(([p, c]) => [p, shown(c)])),
    bundle: writeBundle(/** @type {any} */ (files)),
  }));
}

/** @returns {Promise<Record<string, unknown>>} */
export async function packageGoldens() {
  return {
    "crates/wb-package/tests/golden/hash.json": await hashGolden(),
    "crates/wb-package/tests/golden/zip.json": zipGolden(),
    "crates/wb-package/tests/golden/bundle.json": bundleGolden(),
  };
}
