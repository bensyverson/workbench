// A loader page holds each document as plain text in its own element (`<script type="text/plain" data-wb-doc="<path>">`),
// so nobody JSON-escapes a file by hand. `docsOfPlain` turns those into the list `#wb-docs` holds.
import { test } from "node:test";
import assert from "node:assert/strict";
import { docsOfPlain } from "../docs.js";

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
