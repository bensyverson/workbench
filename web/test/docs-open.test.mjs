// The page opens a file set of several files through `load_texts` (`encodeOpen`), so the editor bar's file picker lists
// them. `openOfDocs` turns the page file's documents into that buffer's object.
import { test } from "node:test";
import assert from "node:assert/strict";
import { instantiateCore } from "./wasm.mjs";
import { readFrame } from "../abi.js";
import { encodeOpen } from "../abi.js";
import { makeCore } from "../host.js";
import { openOfDocs } from "../docs.js";

const dec = (b) => new TextDecoder().decode(b);

test("the Program is the first document of no package, with the text the page holds; packages keep their files in order", () => {
  const open = openOfDocs(
    [
      { name: "main.bench", text: "old" },
      { name: "a/one.bench", text: "1", package: "a" },
      { name: "b/two.bench", text: "2", package: "b" },
      { name: "a/three.bench", text: "3", package: "a" },
    ],
    "main.bench",
    "new",
  );
  assert.deepEqual(open.program, { name: "main.bench", text: "new" });
  assert.deepEqual(open.packages.map((p) => [p.label, p.files.map((f) => f.path)]), [["a", ["a/one.bench", "a/three.bench"]], ["b", ["b/two.bench"]]]);
  assert.equal(dec(open.packages[0].files[1].bytes), "3");
});

test("a page with no documents opens its one text under the page's name", () => {
  assert.deepEqual(openOfDocs([], "page.bench", "bench 1\n"), { program: { name: "page.bench", text: "bench 1\n" }, packages: [], book: [] });
});

test("a document whose role is book is a page of the book: not a Program and not a package's file", () => {
  const open = openOfDocs(
    [
      { name: "main.bench", text: "old" },
      { name: "book/quick-start.md", text: "# Q\n", role: "book" },
      { name: "book/two.md", text: "# Two\n", role: "book" },
    ],
    "main.bench",
    "new",
  );
  assert.deepEqual(open.program, { name: "main.bench", text: "new" });
  assert.deepEqual(open.packages, []);
  assert.deepEqual(open.book.map((b) => [b.path, dec(b.bytes)]), [["book/quick-start.md", "# Q\n"], ["book/two.md", "# Two\n"]]);
});

test("the live text goes to the Program only: a page of the book that shares the Program's name keeps its own text", () => {
  const open = openOfDocs(
    [
      { name: "main.bench", text: "old" },
      { name: "main.bench", text: "# A page named like the Program\n", role: "book" },
    ],
    "main.bench",
    "new",
  );
  assert.deepEqual(open.program, { name: "main.bench", text: "new" });
  assert.deepEqual(open.book.map((b) => [b.path, dec(b.bytes)]), [["main.bench", "# A page named like the Program\n"]]);
});

test("the core opens the encoded files, and the editor bar's picker lists each of them", async () => {
  const core = makeCore((await instantiateCore()).instance.exports);
  core.run("init", []);
  const open = openOfDocs(
    [
      { name: "prog.bench", text: "bench 1\nfn one() -> int { return 1 }\n" },
      { name: "aaa/first.bench", text: "bench 1\n", package: "aaa" },
      { name: "aaa/second.bench", text: "bench 1\n", package: "aaa" },
    ],
    "prog.bench",
    "bench 1\nfn one() -> int { return 1 }\n",
  );
  const { buf } = core.run("loadTexts", [encodeOpen(open), 0]);
  assert.ok(buf instanceof ArrayBuffer, "a frame");
  const blob = dec(readFrame(buf).blob);
  for (const name of ["prog.bench", "aaa/first.bench", "aaa/second.bench"]) assert.ok(blob.includes(name), `${name} in the picker`);
});
