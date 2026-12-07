// The live views over the built wasm (leaf p8UBsO): the editor core and a second instance (the run worker) as the page
// runs them, on a small Program with a framed view of handles (fixtures/strip.bench). A settled job opens the views on
// the run worker's instance; its frames carry the view's patches, a Grip's drag asks for a frame, and the release is one
// edit the editor core applies as a step of its own.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { instantiateCore } from "./wasm.mjs";
import { EVENT, OP, PATCH_ARGS, REQUEST, VIEW_NODE_BASE, encodeEvent, encodeSeen, readFrame } from "../abi.js";
import { requestsOf } from "../dom.js";
import { makeCore } from "../host.js";
import { createMeasure } from "../measure.js";

const DOC = readFileSync(fileURLToPath(new URL("./fixtures/strip.bench", import.meta.url)), "utf8");

/** The ids of the nodes a frame listens for `kind` on, in order. */
function listeners(frame, kind) {
  const out = [];
  const p = frame.patches;
  for (let i = 0; i < p.length; i += 1 + PATCH_ARGS[p[i] - 1]) if (p[i] === OP.LISTEN && p[i + 2] === kind) out.push(p[i + 1]);
  return out;
}

/** Both instances, the text loaded in the editor core and its settled job run on the other. */
async function opened(text = DOC) {
  const editor = makeCore((await instantiateCore()).instance.exports);
  const runner = makeCore((await instantiateCore()).instance.exports);
  const send = (core, op, ...args) => core.run(op, args).buf;
  send(editor, "init");
  send(editor, "load", "strip.bench", text, 0);
  const settled = readFrame(send(editor, "tick", 400));
  const r = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
  const report = send(runner, "runjob", settled.blob.slice(r.a, r.a + r.b));
  const shown = readFrame(send(editor, "report", report));
  return { editor, runner, send, shown };
}

const at = (kind, node, x, y, pointer = 1) => encodeEvent({ node, target: node, kind, pointer, x, y, boxW: 1000, boxH: 1000 });
const down = (node, x, y) => at(EVENT.POINTER_DOWN, node, x, y);

test("a settled job that holds views opens them on the run worker: a chooser and a view of handles, ids above the chrome's", async () => {
  const { runner, send } = await opened();
  const f = readFrame(send(runner, "liveshow", 0));
  const handles = listeners(f, EVENT.POINTER_DOWN);
  assert.equal(handles.length, 3);
  assert.ok(handles.every((id) => id >= VIEW_NODE_BASE), "the view's nodes are in the live range, apart from the editor core's");
  assert.equal(listeners(f, EVENT.CHANGE).length, 1, "the chooser");
});

test("a file with no views opens none", async () => {
  const { runner, send } = await opened("bench 1\nfn one() -> int { return 1 }\n");
  assert.equal(listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN).length, 0);
});

test("a settled job with no views clears the section the last one made, so no dead handles stay on the page", async () => {
  const { editor, runner, send } = await opened();
  assert.ok(listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN).length > 0);
  // the text now holds a syntax error: its report has errors, so no views open on the worker
  send(editor, "edit", 0, 0, "fn (", 2000);
  const settled = readFrame(send(editor, "tick", 4000));
  const r = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
  const report = send(runner, "runjob", settled.blob.slice(r.a, r.a + r.b));
  assert.ok(readFrame(send(editor, "report", report)));
  const shown = send(runner, "liveshow", 0);
  assert.ok(shown instanceof ArrayBuffer, "the page is told the views are gone");
  const f = readFrame(shown);
  assert.equal(f.patches[0], OP.CLEAR);
  assert.equal(f.patches[1], 16, "the views section (wb-core page::VIEWS)");
});

test("a drag asks for a frame, and the release is one edit the editor core applies as one undo step", async () => {
  const { editor, runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  send(runner, "liveevent", down(handle, 400, 500));
  const moved = readFrame(send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500)));
  assert.ok(requestsOf(moved).some((r) => r.kind === REQUEST.TIMER), "a drag in flight asks for a tick");
  const preview = readFrame(send(runner, "livetick"));
  assert.ok(preview.patches.length > 0, "the preview redraws the view");
  const up = readFrame(send(runner, "liveevent", at(EVENT.POINTER_UP, handle, 500, 500)));
  assert.ok(up.hasEdit, "the release carries the one edit");
  const applied = readFrame(send(editor, "commit", up.editStart, up.editDel, up.editText, up.textHash, 1000));
  assert.ok(applied.hasEdit, "the editor applies it as a step, as for an undo");
  const text = DOC.slice(0, up.editStart) + up.editText + DOC.slice(up.editStart + up.editDel);
  const was = DOC.split("\n");
  assert.deepEqual(text.split("\n").filter((l, i) => l !== was[i]).length, 1, "one literal on one line");
  assert.equal(applied.undoDepth, 1);
  const undone = readFrame(send(editor, "undo", 1100));
  assert.equal(undone.editStart, up.editStart);
  assert.equal(undone.editText, DOC.slice(up.editStart, up.editStart + up.editDel));
});

test("a commit for text that has changed since the drag began is refused", async () => {
  const { editor, runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  send(runner, "liveevent", down(handle, 400, 500));
  send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500));
  send(runner, "livetick");
  const up = readFrame(send(runner, "liveevent", at(EVENT.POINTER_UP, handle, 500, 500)));
  send(editor, "edit", 0, 0, "\n", 900);
  assert.equal(send(editor, "commit", up.editStart, up.editDel, up.editText, up.textHash, 1000), -2);
});

test("a cancel for a handle the view no longer holds takes the preview back, and nothing is committed", async () => {
  const { runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  send(runner, "liveevent", down(handle, 400, 500));
  send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 600, 500));
  send(runner, "livetick");
  const gone = readFrame(send(runner, "liveevent", encodeEvent({ node: 987654321, target: 987654321, kind: EVENT.POINTER_CANCEL, pointer: 1 })));
  assert.ok(!gone.hasEdit);
  assert.ok(gone.patches.length > 0, "the view is drawn again as it was");
  assert.equal(readFrame(send(runner, "livetick")).patches.length, 0, "no drag is left to preview");
});

test("another pointer's release neither commits nor ends the drag", async () => {
  const { runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  send(runner, "liveevent", down(handle, 400, 500));
  const other = readFrame(send(runner, "liveevent", at(EVENT.POINTER_UP, handle, 900, 500, 2)));
  assert.ok(!other.hasEdit);
  const moved = readFrame(send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500)));
  assert.ok(requestsOf(moved).some((r) => r.kind === REQUEST.TIMER));
});

test("the render check's finding joins the report and the findings list", async () => {
  const bad = DOC.replace("el(.text, .(at: vec2(p.mark, 12.0), ", "el(.text, .(");
  assert.notEqual(bad, DOC);
  const { shown } = await opened(bad);
  assert.ok(shown.diags.length >= 1, "the underline is there");
  assert.match(new TextDecoder().decode(shown.blob), /W007/, "and the findings list names the code");
});

/** What the page measures with: 5.5 px a character, as a canvas of a narrow face would. */
const narrow = createMeasure(() => ({ font: "", measureText: (text) => ({ width: text.length * 5.5 }) }));

/** The one request of kind `kind` a frame carries, with its bytes. */
function requestBytes(frame, kind) {
  const r = requestsOf(frame).find((q) => q.kind === kind);
  return r ? frame.blob.slice(r.a, r.a + r.b) : null;
}

/** The id of the node a frame marks as a box. */
function markedBox(frame) {
  const p = frame.patches;
  for (let i = 0; i < p.length; i += 1 + PATCH_ARGS[p[i] - 1]) if (p[i] === OP.MARK_BOX) return p[i + 1];
  return null;
}

test("the chooser offers a panel, which draws once the page has measured its strings", async () => {
  const { runner, send } = await opened();
  const shown = readFrame(send(runner, "liveshow", 0));
  const picker = listeners(shown, EVENT.CHANGE)[0];
  const panel = readFrame(send(runner, "livechoose", picker, EVENT.CHANGE, 2));
  const host = markedBox(panel);
  assert.ok(host !== null && host >= VIEW_NODE_BASE - 0, "the panel's host is a box the page reports the size of");
  assert.equal(requestBytes(panel, REQUEST.MEASURE), null, "no size, no ask");
  // the page reports the host's size, and the core asks for the widths it needs, once
  const sized = readFrame(send(runner, "liveevent", encodeEvent({ node: host, target: host, kind: EVENT.RESIZE, boxW: 300, boxH: 200 })));
  let ask = requestBytes(sized, REQUEST.MEASURE);
  assert.ok(ask, "the panel asks the page to measure");
  let drawn = null;
  for (let rounds = 0; ask && rounds < 10; rounds++) {
    const f = readFrame(send(runner, "livemeasured", narrow.answer(ask)));
    ask = requestBytes(f, REQUEST.MEASURE);
    if (f.patches.length) drawn = f;
  }
  assert.ok(drawn, "the panel draws");
  assert.match(new TextDecoder().decode(drawn.blob), /a is 20\.0/);
});

test("a release the page says is outside what it sees of the view cancels; the same release judged by the marked box commits", async () => {
  const seen = encodeSeen({ view: { left: 0, top: 0, right: 800, bottom: 1000 }, overflow: { left: 0, top: 0, right: 1000, bottom: 1000 }, area: null });
  const drag = async (op, release) => {
    const { runner, send } = await opened();
    const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
    send(runner, "liveevent", down(handle, 400, 500));
    send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500));
    send(runner, "livetick");
    return readFrame(send(runner, op, ...release(handle)));
  };
  const up = (handle) => at(EVENT.POINTER_UP, handle, 900, 500);
  assert.ok((await drag("liveevent", (h) => [up(h)])).hasEdit, "inside the 1000 pixel marked box");
  assert.ok((await drag("liveeventseen", (h) => [up(h), seen])).hasEdit === false, "outside the 800 the page sees");
});

// A release's Seen comes from the page: bytes that are short, not finite or backwards must be read as an event alone or
// judged, never panic the core (a wasm panic restarts it).
test("a release with a short, empty, non-finite or backwards Seen is answered, and the core goes on", async () => {
  const good = encodeSeen({ view: { left: 0, top: 0, right: 800, bottom: 1000 }, overflow: { left: 0, top: 0, right: 1000, bottom: 1000 }, area: null });
  const nan = encodeSeen({ view: { left: NaN, top: 0, right: 800, bottom: 1000 }, overflow: { left: 0, top: 0, right: 1000, bottom: 1000 }, area: null });
  const backwards = encodeSeen({ view: { left: 800, top: 1000, right: 0, bottom: 0 }, overflow: { left: 5, top: 5, right: 1, bottom: 1 }, area: { left: 9, top: 9, right: -9, bottom: -9 } });
  const inf = encodeSeen({ view: { left: -Infinity, top: -Infinity, right: Infinity, bottom: Infinity }, overflow: { left: 0, top: 0, right: 1, bottom: 1 }, area: null });
  const flagged = good.slice(); // area flag set over zeros
  flagged[0] = 1;
  const odd = [new Uint8Array(0), good.slice(0, 3), good.slice(0, good.length - 1), nan, backwards, inf, flagged, new Uint8Array(good.length + 7).fill(0xff)];
  for (const [i, seen] of odd.entries()) {
    const { runner, send } = await opened();
    const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
    send(runner, "liveevent", down(handle, 400, 500));
    send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500));
    send(runner, "livetick");
    const up = readFrame(send(runner, "liveeventseen", at(EVENT.POINTER_UP, handle, 900, 500), seen));
    assert.ok(up, `case ${i} is answered`);
    assert.ok(readFrame(send(runner, "livetick")), `case ${i}: the core goes on`);
  }
});
