// Downloads: the plain link where the page has no host, the host's save where it resolves
// (late, and never awaited by boot), and a declined save is said, not thrown.
import { test } from "node:test";
import assert from "node:assert/strict";
import { installDocument } from "./fake-dom.mjs";
import { download, probeDownloads } from "../host.js";

const bytes = new TextEncoder().encode("<!doctype html>");

test("without a host the file goes out as a link, and probing never throws", async () => {
  const doc = installDocument();
  const made = [];
  globalThis.URL.createObjectURL = (b) => { made.push(b); return "blob:x"; };
  delete globalThis.claude;
  probeDownloads();
  assert.equal(await download("a.html", bytes, "text/html"), "");
  assert.equal(made.length, 1);
  assert.equal(doc.body.children.length, 0, "the temporary link is removed");
  globalThis.claude = { use() { throw new Error("no host"); } };
  probeDownloads();
  globalThis.claude = { use: () => Promise.reject(new Error("no")) };
  probeDownloads();
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(await download("a.html", bytes, "text/html"), "");
  assert.equal(made.length, 2, "an unavailable host leaves the plain link");
});

test("a host that resolves late takes over, and a declined save is a message", async () => {
  installDocument();
  const made = [];
  globalThis.URL.createObjectURL = (b) => { made.push(b); return "blob:x"; };
  let resolve;
  const saved = [];
  let decline = false;
  globalThis.claude = {
    use: (name) => { assert.equal(name, "downloads"); return new Promise((r) => { resolve = r; }); },
  };
  probeDownloads(); // returns at once: boot does not wait for the host
  assert.equal(await download("a.html", bytes, "text/html"), "");
  assert.equal(made.length, 1, "before the host answers, the link");
  resolve({
    save: async (r) => {
      saved.push(r);
      if (decline) throw { code: "declined", message: "no" };
      return { status: "saved" };
    },
  });
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(await download("b.html", bytes, "text/html"), "");
  assert.equal(saved.length, 1);
  assert.equal(saved[0].filename, "b.html");
  assert.ok(saved[0].data instanceof Blob && saved[0].data.size === bytes.length);
  assert.equal(made.length, 1, "no link when the host saves");
  decline = true;
  const said = await download("c.html", bytes, "text/html");
  assert.match(said, /c\.html was not saved: the save was declined/);
});
