// A picked file in the page's core (bench/HOST.md [host.blob], [host.file-control]): the run worker's compiled wasm,
// driven as the page drives it, sums the file's bytes to the same state hash every engine of the kit reaches
// (fixtures/file-sum.hash, which crates/wb-run holds the tree, IR and LIR engines to).
import { test } from "node:test";
import { docArgs } from "./docArgs.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { instantiateCore } from "./wasm.mjs";
import { OP, PATCH_ARGS, REQUEST, readFrame } from "../abi.js";
import { requestsOf } from "../dom.js";
import { makeCore } from "../host.js";

const fixture = (name) => readFileSync(fileURLToPath(new URL(`./fixtures/${name}`, import.meta.url)), "utf8");

/** The ids of the nodes a frame gives the attribute `name` the value `value`. */
function withAttr(frame, name, value) {
  const out = [];
  const p = frame.patches;
  for (let i = 0; i < p.length; i += 1 + PATCH_ARGS[p[i] - 1]) {
    if (p[i] === OP.ATTR && frame.str(p[i + 2], p[i + 3]) === name && frame.str(p[i + 4], p[i + 5]) === value) out.push(p[i + 1]);
  }
  return out;
}

async function opened() {
  const editor = makeCore((await instantiateCore()).instance.exports);
  const { instance, counters } = await instantiateCore();
  const runner = makeCore(instance.exports);
  const send = (core, op, ...args) => core.run(op, args).buf;
  send(editor, "init");
  send(editor, "loadTexts", ...docArgs("file-sum.bench", fixture("file-sum.bench"), 0));
  const settled = readFrame(send(editor, "tick", 400));
  const r = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
  const report = send(runner, "runjob", settled.blob.slice(r.a, r.a + r.b));
  assert.ok(readFrame(send(editor, "report", report)));
  const shown = readFrame(send(runner, "liveshow", 0));
  return { runner, instance, counters, send, shown };
}

const file = (name, type, text) => ({ name, type, bytes: new TextEncoder().encode(text) });

test("a dropped file is summed by the page's compiled core to the hash every engine reaches", async () => {
  const { runner, instance, counters, send, shown } = await opened();
  const [zone] = withAttr(shown, "data-wb-drop", "files");
  assert.ok(zone, "an element takes the drop");
  const buf = send(runner, "livefiles", zone, "files", [file("notes.txt", "text/plain", "hello")]);
  assert.ok(buf instanceof ArrayBuffer, "the views are drawn again");
  const x = instance.exports;
  const n = x.live_record();
  const record = JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.frame_ptr(), n)));
  assert.equal(record.hashes.at(-1).hash, fixture("file-sum.hash").trim());
  assert.ok(record.blobs, "the record stores the file");
  assert.ok(counters.call > 0, "the hooks ran compiled");
});

test("the core says over the page why it refused a file dropped on a view", async () => {
  const { runner, send, shown } = await opened();
  const [zone] = withAttr(shown, "data-wb-drop", "files");
  const f = readFrame(send(runner, "livefiles", zone, "files", [file("a", "", "1"), file("b", "", "2")]));
  const said = requestsOf(f).filter((r) => r.kind === REQUEST.SAY).map((r) => f.str(r.a, r.b));
  assert.equal(said.length, 1);
  assert.match(said[0], /one file at a time/);
});
