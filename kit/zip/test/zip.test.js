// The writer is held to outside readers, not to an inverse of itself: the system's `unzip` where there is one, and a
// walk of the bytes by the format's own field offsets with Node's CRC32.

import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { crc32 as nodeCrc32 } from "node:zlib";
import { crc32, zipStored } from "../index.js";

const UNZIP = "/usr/bin/unzip";
const text = (/** @type {string} */ s) => new TextEncoder().encode(s);
const noise = (/** @type {number} */ n) => Uint8Array.from({ length: n }, (_, i) => (i * 2654435761) >>> 24);

/** The archive read from its end record: the central directory's entries, each with its local header and data. @param {Uint8Array} zip */
function walk(zip) {
  const v = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  const u16 = (/** @type {number} */ at) => v.getUint16(at, true);
  const u32 = (/** @type {number} */ at) => v.getUint32(at, true);
  const name = (/** @type {number} */ at, /** @type {number} */ n) => new TextDecoder("utf-8", { fatal: true }).decode(zip.subarray(at, at + n));
  const end = zip.length - 22;
  assert.equal(u32(end), 0x06054b50, "end record");
  assert.deepEqual([u16(end + 4), u16(end + 6), u16(end + 20)], [0, 0, 0], "one disk, no comment");
  const count = u16(end + 10);
  assert.equal(u16(end + 8), count);
  const start = u32(end + 16);
  assert.equal(start + u32(end + 12), end, "the directory ends where the end record starts");
  let at = start, next = 0;
  const entries = [];
  for (let i = 0; i < count; i++) {
    assert.equal(u32(at), 0x02014b50, "central header");
    const [flags, method, crc, packed, size, n] = [u16(at + 8), u16(at + 10), u32(at + 16), u32(at + 20), u32(at + 24), u16(at + 28)];
    const local = u32(at + 42);
    assert.equal(local, next, "local headers follow one another from byte 0");
    assert.equal(u32(local), 0x04034b50, "local header");
    assert.deepEqual(
      [u16(local + 6), u16(local + 8), u32(local + 14), u32(local + 18), u32(local + 22), u16(local + 26), u16(local + 28)],
      [flags, method, crc, packed, size, n, 0], "the local header says what the directory says");
    assert.equal(u32(local + 10), u32(at + 12), "one time and date");
    assert.equal(name(local + 30, n), name(at + 46, n));
    const data = zip.subarray(local + 30 + n, local + 30 + n + size);
    entries.push({ name: name(at + 46, n), flags, method, crc, packed, size, data: data.slice(), date: u16(at + 14) });
    next = local + 30 + n + size;
    at += 46 + n + u16(at + 30) + u16(at + 32);
  }
  assert.equal(next, start, "the directory follows the last entry");
  assert.equal(at, end);
  return entries;
}

/** @param {import("node:test").TestContext} t @param {Uint8Array} zip @param {string[]} args */
function unzip(t, zip, args) {
  const dir = mkdtempSync(join(tmpdir(), "zip-test-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const path = join(dir, "a.zip");
  writeFileSync(path, zip);
  return execFileSync(UNZIP, [...args, path], { maxBuffer: 1 << 24 });
}

test("crc32 is the zip CRC: the check value, nothing, and what Node's own gives", () => {
  assert.equal(crc32(text("123456789")), 0xcbf43926);
  assert.equal(crc32(new Uint8Array()), 0);
  const bytes = noise(70000);
  assert.equal(crc32(bytes), nodeCrc32(bytes));
});

test("one entry is stored as it is, with its CRC, its sizes and the UTF-8 name flag", () => {
  const bytes = noise(3000);
  const [e, ...rest] = walk(zipStored([{ name: "voice.wav", bytes }]));
  assert.equal(rest.length, 0);
  assert.deepEqual([e.name, e.method, e.flags, e.size, e.packed, e.crc], ["voice.wav", 0, 0x0800, 3000, 3000, nodeCrc32(bytes)]);
  assert.deepEqual(e.data, bytes);
  assert.equal(e.date, 0x0021, "1980-01-01, so the same files make the same bytes");
});

test("several entries keep their order and paths: a folder of files, an empty one, a name outside ASCII", () => {
  const entries = [
    { name: "Face.ufo/metainfo.plist", bytes: text("<plist/>") },
    { name: "Face.ufo/glyphs/empty.glif", bytes: new Uint8Array() },
    { name: "Face.ufo/glyphs/é—ß.glif", bytes: noise(10) },
  ];
  const got = walk(zipStored(entries));
  assert.deepEqual(got.map((e) => [e.name, e.data]), entries.map((e) => [e.name, e.bytes]));
});

test("an entry's bytes may be a view into a larger buffer", () => {
  const whole = noise(100);
  const [e] = walk(zipStored([{ name: "part.parquet", bytes: whole.subarray(10, 20) }]));
  assert.deepEqual(e.data, whole.slice(10, 20));
});

test("a name that is not a plain relative path is refused, and so is a name twice", () => {
  const bytes = text("x");
  for (const name of ["", "/etc/x", "../x", "a/../x", "a//x", "a/", "./x", "a\\x", "a\0b"]) assert.throws(() => zipStored([{ name, bytes }]), /zip entry name/, JSON.stringify(name));
  assert.throws(() => zipStored([{ name: "a", bytes }, { name: "a", bytes }]), /twice/);
  assert.equal(walk(zipStored([{ name: "..a/b..", bytes }]))[0].name, "..a/b..", "dots inside a name are the name's");
});

test("what a plain zip cannot hold is refused: too long a name, too many entries", () => {
  const bytes = new Uint8Array();
  assert.throws(() => zipStored([{ name: "n".repeat(65536), bytes }]), /too long/);
  assert.throws(() => zipStored(Array.from({ length: 65535 }, (_, i) => ({ name: `f${i}`, bytes }))), /too many/);
});

test("no entries make an archive of the end record alone", () => {
  assert.deepEqual(walk(zipStored([])), []);
});

test("the system's unzip reads the archive: every CRC holds and the contents come back", { skip: !existsSync(UNZIP) }, (t) => {
  const entries = [{ name: "a.glyphs", bytes: text("{ glyphs = (); }\n") }, { name: "dir/b.wav", bytes: noise(100000) }, { name: "dir/empty", bytes: new Uint8Array() }];
  const zip = zipStored(entries);
  assert.match(unzip(t, zip, ["-t"]).toString(), /No errors detected/);
  assert.deepEqual(new Uint8Array(unzip(t, zip, ["-p"])), new Uint8Array(Buffer.concat(entries.map((e) => e.bytes))));
  assert.deepEqual(unzip(t, zip, ["-Z1"]).toString().trim().split("\n"), entries.map((e) => e.name));
});
