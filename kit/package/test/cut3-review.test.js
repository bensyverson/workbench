// @ts-nocheck: the definitions here are minimal and cast loosely.
// Review probes of 907449e (leaf gZxU8R: the image kind of a data file, K019 and the PNG reader deleted), by rev-cut3.
// A page-layout package with a typeface's metrics as a data file and the typeface itself, a binary file, beside it:
// neither a founding example. The loading tests were green on their first run and pin what a differential against the
// parent commit found unchanged (132 package cases, identical); the last two are the review's findings.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { defineDialect, defineGrammar, name, data, KIT_VERSION } from "../../define/index.js";
import { lensDecl } from "../../define/fixtures/controls-dialects.js";
import { checkPackage, loadPackage, hashText, readBundle, writeBundle, isBytes } from "../index.js";

/** Not UTF-8, as a font file is not. */
const OTF = new Uint8Array([0x4f, 0x54, 0x54, 0x4f, 0, 1, 0, 0, 0xff, 0xfe, 0x80]);
const FILES = { face: { kind: "json", path: "faces/face.json", note: "a typeface's metrics" }, kerning: { kind: "csv", path: "faces/kerning.csv", note: "one pair a row" }, image: { kind: "text", path: "faces/image.txt", note: "a text file merely named image" } };
const DATA = { "faces/face.json": `{ "unitsPerEm": 1000 }`, "faces/kerning.csv": "left,right,by\nA,V,-80\n", "faces/image.txt": "specimen\n" };

/** The layout package's definitions: the lens bench's shape under another name, with data files. @param {Record<string, any>} [files] */
function defs(files = FILES) {
  const dialect = defineDialect({ ...lensDecl(), name: "layout", files });
  const grammar = defineGrammar(dialect, { root: "doc", constructs: { doc: { opens: [name()], slots: { margin: { kind: "decl", args: [data("number")] } } } } });
  return { dialect, grammar };
}
/** @param {Record<string, any>} data  the package's data files @param {{ unlisted?: string[] }} [o] */
async function pkg(data, { unlisted = [] } = {}) {
  const all = { "layout.dialect.js": `import { defineDialect } from "kit/define";\n`, "layout.grammar.js": `import { defineGrammar } from "kit/define";\nimport "./layout.dialect.js";\n`, ...data };
  const hashes = {};
  for (const [p, t] of Object.entries(all)) if (!unlisted.includes(p)) hashes[p] = await hashText(t);
  return { ...all, "wb-package.json": JSON.stringify({ name: "layout", version: "0.1.0", kit: KIT_VERSION, entry: { dialect: "layout.dialect.js", grammar: "layout.grammar.js" }, files: hashes }) };
}
const load = async (files, d = defs()) => loadPackage(files, { kitVersion: KIT_VERSION, importModule: async (p) => (p === "layout.dialect.js" ? { d: d.dialect } : { g: d.grammar }) });
const codes = (r) => r.diagnostics.map((x) => x.code);

test("text, json and csv data files load by path, each named by its files entry; a file merely named image is a text file", async () => {
  const r = await load(await pkg(DATA));
  assert.deepEqual(r.diagnostics, []);
  assert.deepEqual(r.data, {
    "faces/face.json": { path: "faces/face.json", kind: "json", from: "files.face", text: `{ "unitsPerEm": 1000 }`, value: { unitsPerEm: 1000 } },
    "faces/kerning.csv": { path: "faces/kerning.csv", kind: "csv", from: "files.kerning", text: "left,right,by\nA,V,-80\n" },
    "faces/image.txt": { path: "faces/image.txt", kind: "text", from: "files.image", text: "specimen\n" },
  });
});

test("a binary file the manifest lists and the Dialect does not name is hashed, checked and bundled as bytes, and is no data file", async () => {
  const files = await pkg({ ...DATA, "faces/face.otf": OTF });
  assert.equal(JSON.parse(files["wb-package.json"]).files["faces/face.otf"], await hashText(OTF));
  assert.deepEqual((await checkPackage(files, { kitVersion: KIT_VERSION })).diagnostics, []);
  const r = await load(files);
  assert.deepEqual(r.diagnostics, []);
  assert.deepEqual(Object.keys(r.data), ["faces/face.json", "faces/kerning.csv", "faces/image.txt"]);
  const back = readBundle(writeBundle(files));
  assert.deepEqual(back.diagnostics, []);
  assert.deepEqual([...back.files["faces/face.otf"]], [...OTF]);
  assert.deepEqual((await checkPackage(back.files, { kitVersion: KIT_VERSION })).diagnostics, []);
  // held and not listed is K005, as for any file; changed after hashing is K006
  assert.deepEqual(codes(await checkPackage(await pkg({ ...DATA, "faces/face.otf": OTF }, { unlisted: ["faces/face.otf"] }), { kitVersion: KIT_VERSION })), ["K005"]);
  assert.deepEqual(codes(await checkPackage({ ...files, "faces/face.otf": new Uint8Array([1, 2, 3]) }, { kitVersion: KIT_VERSION })), ["K006"]);
});

test("K017 and K018 for each kind: a file not held, and one that does not decode (bytes that are not UTF-8 as text, json or csv; json that does not parse)", async () => {
  for (const path of Object.keys(DATA)) {
    const { [path]: _, ...rest } = DATA;
    const missing = await load(await pkg(rest));
    assert.deepEqual(codes(missing), ["K017"], path);
    assert.ok(missing.diagnostics[0].message.includes(`names ${path}, which the package does not hold`), missing.diagnostics[0].message);
    const binary = await load(await pkg({ ...DATA, [path]: OTF }));
    assert.deepEqual(codes(binary), ["K018"], path);
    assert.match(binary.diagnostics[0].message, /is a (text|json|csv) file and is not UTF-8 text/);
    assert.equal(binary.diagnostics[0].file, path);
  }
  assert.deepEqual(codes(await load(await pkg({ ...DATA, "faces/face.json": "{ unitsPerEm: 1000 }" }))), ["K018"]);
  // one diagnostic a file, every file judged
  assert.deepEqual(codes(await load(await pkg({ "faces/face.json": "{", "faces/kerning.csv": OTF }))), ["K018", "K018", "K017"]);
});

// Finding 2 (low, to file): isBytes lost its last caller and its last test with kit/package's PNG reader. It is still
// exported and the README still calls it "the realm-safe Uint8Array test they use" (textOf and bytesOf do not call
// it). `export const isBytes = (v) => false` passes all of kit/package, kit/run and kit/page (878 tests). This pins
// what the README promises; the other fix is to retire the export with its README line.
test("isBytes is true of a Uint8Array from this realm or another, and of nothing that merely has a length", () => {
  const foreign = runInNewContext("new Uint8Array([1, 2, 3])");
  assert.ok(!(foreign instanceof Uint8Array), "the probe is really foreign");
  assert.equal(isBytes(foreign), true);
  assert.equal(isBytes(OTF), true);
  for (const v of ["abc", { length: 3 }, [1, 2, 3], new Uint16Array(2), new DataView(new ArrayBuffer(2)), null, undefined]) assert.equal(isBytes(v), false, String(v));
});

// Finding 1 (low, to file): kit/START.md, which a blind agent reads first, still offers a PNG as a data file "named by
// your Dialect where it reads them". No kind takes one: `kind: "image"` is D034, and a PNG named as text, json or csv is
// K018 (not UTF-8), as the test above shows for bytes that are not text. The fix is the doc's: name kinds the loader takes.
test("kit/START.md offers no kind of data file that the loader refuses", () => {
  const row = readFileSync(new URL("../../START.md", import.meta.url), "utf8").split("\n").find((l) => l.includes("optional data files"));
  assert.ok(row, "the package table's data-file row");
  assert.doesNotMatch(row, /PNG|picture|image/i);
});
