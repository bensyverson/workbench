// A loader page holds each document as plain text in its own element (`<script type="text/plain" data-wb-doc="<path>">`),
// so nobody JSON-escapes a file by hand. `docsOfPlain` turns those into the list `#wb-docs` holds.
import { test } from "node:test";
import assert from "node:assert/strict";
import { docsOfJson, docsOfPlain, openOfDocs, textOf } from "../docs.js";

test("a path says what a document is: the Program, a package file, or a book page", () => {
  const docs = docsOfPlain([
    { path: "a.bench", text: "bench 1\n" },
    { path: "packages/geo/shapes.bench", text: "bench 1\n// geo\n" },
    { path: "packages/geo/wb-package.json", text: "{}" },
    { path: "book/quick-start.md", text: "# Q\n" },
  ]);
  assert.deepEqual(docs, [
    { name: "a.bench", text: "bench 1\n" },
    { name: "shapes.bench", text: "bench 1\n// geo\n", package: "geo" },
    { name: "wb-package.json", text: "{}", package: "geo" },
    { name: "book/quick-start.md", text: "# Q\n", role: "book" },
  ]);
});

test("one newline right after the opening tag is not part of the text, so a person can start the file on its own line", () => {
  assert.deepEqual(docsOfPlain([{ path: "a.bench", text: "\nbench 1\n" }]), [{ name: "a.bench", text: "bench 1\n" }]);
  assert.deepEqual(docsOfPlain([{ path: "a.bench", text: "\n\nx" }]), [{ name: "a.bench", text: "\nx" }]);
});

// A file that is not text (a picture, a ROM) is base64 in its own element (`<script type="application/octet-stream"
// data-wb-doc="<path>" data-wb-encoding="base64">`); a text file stays plain text.
const PNG_HEAD = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0xff, 0x00]);
const PNG_B64 = "iVBORw0KGgr/AA==";

test("a base64 element is the file's own bytes, and a newline or indent around the data is not part of it", () => {
  const docs = docsOfPlain([
    { path: "a.bench", text: "bench 1\n" },
    { path: "packages/pic/cat.png", text: `\n  ${PNG_B64.slice(0, 8)}\n  ${PNG_B64.slice(8)}\n`, encoding: "base64" },
  ]);
  assert.deepEqual(docs[0], { name: "a.bench", text: "bench 1\n" });
  assert.equal(docs[1].name, "cat.png");
  assert.equal(docs[1].package, "pic");
  assert.equal(docs[1].text, undefined, "no text is guessed for a file that is not text");
  assert.deepEqual([...docs[1].bytes], [...PNG_HEAD]);
});

test("a malformed element is refused with a finding that names the file, never guessed", () => {
  assert.throws(() => docsOfPlain([{ path: "packages/pic/cat.png", text: "iVBO*w", encoding: "base64" }]), /packages\/pic\/cat\.png.*base64/s);
  assert.throws(() => docsOfPlain([{ path: "packages/p/x.bin", text: "A", encoding: "base64" }]), /x\.bin.*base64/s);
  assert.throws(() => docsOfPlain([{ path: "packages/p/x.bin", text: "AAAA", encoding: "gzip" }]), /x\.bin.*encoding.*gzip/s);
  assert.throws(() => docsOfPlain([{ path: "packages/p/x.bin", text: "AAAA", encoding: "" }]), /x\.bin/);
  assert.deepEqual(docsOfPlain([{ path: "packages/p/x.bin", text: "AAAA", encoding: "base64" }])[0].bytes, new Uint8Array([0, 0, 0]));
});

// The loader writer puts a text file holding CR or NUL in a base64 element (the HTML parser would rewrite it in
// plain text), a Program included: it reads as the file's own bytes and opens as the editor's text again.
test("a Program held as base64 reads as its bytes and opens as its own text", () => {
  const crlf = "bench 1\r\nfn one() -> int { return 1 }\r\n";
  const docs = docsOfPlain([{ path: "a.bench", text: Buffer.from(crlf).toString("base64"), encoding: "base64" }]);
  assert.deepEqual([...docs[0].bytes], [...new TextEncoder().encode(crlf)]);
  const open = openOfDocs(docs, "a.bench", textOf(docs[0]));
  assert.equal(open.program.text, crlf, "the editor gets the file's own text back, CR and all");
  assert.equal(textOf({ name: "x", text: "held" }), "held", "plain text as it is");
  assert.equal(textOf({ name: "x" }), "", "no text and no bytes is empty");
});

test("a base64 Program keeps its byte-order mark, as a plain-text one does", () => {
  const src = "﻿bench 1\r\n";
  const docs = docsOfPlain([{ path: "a.bench", text: Buffer.from(src).toString("base64"), encoding: "base64" }]);
  assert.equal(openOfDocs(docs, "a.bench", textOf(docs[0])).program.text, src);
});

test("the single-file page's list reads the same: text entries as before, base64 entries as bytes, bad ones refused", () => {
  const docs = docsOfJson([
    { name: "a.bench", text: "bench 1\n" },
    { name: "cat.png", encoding: "base64", data: PNG_B64, package: "pic" },
    { name: "book/q.md", text: "# Q\n", role: "book" },
  ]);
  assert.deepEqual(docs[0], { name: "a.bench", text: "bench 1\n" });
  assert.deepEqual(docs[2], { name: "book/q.md", text: "# Q\n", role: "book" });
  assert.deepEqual([...docs[1].bytes], [...PNG_HEAD]);
  assert.equal(docs[1].package, "pic");
  assert.throws(() => docsOfJson([{ name: "x.bin", encoding: "base64", data: "A*A=", package: "p" }]), /x\.bin.*base64/s);
  assert.throws(() => docsOfJson([{ name: "x.bin", encoding: "hex", data: "00", package: "p" }]), /x\.bin.*hex/s);
  assert.throws(() => docsOfJson([{ name: "x.bin", encoding: "base64", package: "p" }]), /x\.bin/);
  assert.deepEqual(docsOfJson([{ name: "a.bench", text: "t" }]), [{ name: "a.bench", text: "t" }], "an old page opens");
});

test("the core is handed a file's bytes as they are: a picture is not run through the text encoder", () => {
  const docs = docsOfPlain([
    { path: "a.bench", text: "bench 1\n" },
    { path: "packages/pic/cat.png", text: PNG_B64, encoding: "base64" },
    { path: "packages/pic/pic.bench", text: "bench 1\né" },
  ]);
  const open = openOfDocs(docs, "a.bench", "bench 1\n");
  assert.deepEqual(open.packages[0].files.map((f) => f.path), ["cat.png", "pic.bench"]);
  assert.deepEqual([...open.packages[0].files[0].bytes], [...PNG_HEAD]);
  assert.deepEqual([...open.packages[0].files[1].bytes], [...new TextEncoder().encode("bench 1\né")]);
});
