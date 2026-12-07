// The live views over the built wasm (leaf p8UBsO): the editor core and a second instance (the run worker) as the page
// runs them, on a small Program with a framed view of handles (fixtures/strip.bench). A settled job opens the views on
// the run worker's instance; its frames carry the view's patches, a Grip's drag asks for display frames (`FRAMES`), and the release is one
// edit the editor core applies as a step of its own.
import { test } from "node:test";
import { docArgs } from "./docArgs.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { instantiateCore } from "./wasm.mjs";
import { EVENT, OP, PATCH_ARGS, REQUEST, VIEW_NODE_BASE, VIEW_NODE_SPAN, encodeEvent, encodeSeen, readFrame } from "../abi.js";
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
  send(editor, "loadTexts", ...docArgs("strip.bench", text, 0));
  const settled = readFrame(send(editor, "tick", 400));
  const r = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
  const report = send(runner, "runjob", settled.blob.slice(r.a, r.a + r.b));
  const shown = readFrame(send(editor, "report", report));
  return { editor, runner, send, shown };
}

const at = (kind, node, x, y, pointer = 1) => encodeEvent({ node, target: node, kind, pointer, x, y, boxW: 1000, boxH: 1000 });
const down = (node, x, y) => at(EVENT.POINTER_DOWN, node, x, y);

test("a settled job that holds views opens them on the run worker: every view drawn at once, ids above the chrome's, no chooser", async () => {
  const { runner, send } = await opened();
  const f = readFrame(send(runner, "liveshow", 0));
  const handles = listeners(f, EVENT.POINTER_DOWN);
  assert.equal(handles.length, 3);
  assert.ok(handles.every((id) => id >= VIEW_NODE_BASE), "the view's nodes are in the live range, apart from the editor core's");
  assert.equal(listeners(f, EVENT.CHANGE).length, 0, "no chooser: each view has a pane of its own");
});

test("a file with no views opens none", async () => {
  const { runner, send } = await opened("bench 1\nfn one() -> int { return 1 }\n");
  assert.equal(listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN).length, 0);
});

test("a text that does not build keeps the run and its views (kit/core); one with no views has no run and nothing to draw", async () => {
  const { editor, runner, send } = await opened();
  assert.ok(listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN).length > 0);
  const settle = (at) => {
    const settled = readFrame(send(editor, "tick", at));
    const r = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
    assert.ok(readFrame(send(editor, "report", send(runner, "runjob", settled.blob.slice(r.a, r.a + r.b)))));
  };
  // the text now holds a syntax error: the run and its views are kept, so nothing on the page changes
  send(editor, "edit", 0, 0, "fn (", 2000);
  settle(4000);
  const kept = send(runner, "liveshow", 0);
  assert.ok(kept instanceof ArrayBuffer);
  assert.equal(readFrame(kept).patches.length, 0, "the views stay as they were");
  // a text that builds and holds no Program with views has no run
  send(editor, "replace", "bench 1\nfn n() -> int { return 1 }\n", 0, 5000);
  settle(7000);
  const shown = send(runner, "liveshow", 0);
  assert.ok(shown instanceof ArrayBuffer);
  // no view has a host to clear: the one pane the run worker still draws is the Debugger's, in a fixed host of the chrome and
  // its own id slot (it steps a file's functions with no run), never a view's (hosts from 1 << 19 up, ids from slot 8)
  const p = readFrame(shown).patches;
  const cleared = [];
  for (let i = 0; i < p.length; i += 1 + PATCH_ARGS[p[i] - 1]) if (p[i] === OP.CLEAR) cleared.push(p[i + 1]);
  const slot = (id) => (id >= VIEW_NODE_BASE ? (id - VIEW_NODE_BASE) / VIEW_NODE_SPAN | 0 : -1);
  assert.ok(cleared.every((id) => (id < 1 << 19 && id > 0) || slot(id) === 7), `no view's host is cleared: ${cleared}`);
});

test("the report that opens the views gives each a pane: a tab titled by its declared name and a host of its own", async () => {
  const { shown } = await opened();
  const text = new TextDecoder().decode(shown.blob);
  for (const name of ["strip", "plain", "readout"]) assert.ok(text.includes(name), `a pane named ${name}`);
});

test("a drag asks for a frame, and the release is one edit the editor core applies as one undo step", async () => {
  const { editor, runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  const pressed = readFrame(send(runner, "liveevent", down(handle, 400, 500)));
  const moved = readFrame(send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500)));
  const said = [pressed, moved].flatMap((f) => requestsOf(f)).filter((r) => r.kind === REQUEST.FRAMES);
  assert.deepEqual(said.map((r) => r.a), [1], "a drag in flight asks for display frames");
  const preview = readFrame(send(runner, "liveframe", 1000));
  assert.ok(preview.patches.length > 0, "the preview redraws the view");
  const up = readFrame(send(runner, "liveevent", at(EVENT.POINTER_UP, handle, 500, 500)));
  assert.ok(up.hasEdit, "the release carries the one edit");
  const applied = readFrame(send(editor, "commit", up.editStart, up.editDel, up.editText, up.textHash, up.editMoves, 1000));
  assert.ok(applied.hasEdit, "the editor applies it as a step, as for an undo");
  const text = DOC.slice(0, up.editStart) + up.editText + DOC.slice(up.editStart + up.editDel);
  const was = DOC.split("\n");
  assert.deepEqual(text.split("\n").filter((l, i) => l !== was[i]).length, 1, "one literal on one line");
  assert.equal(applied.undoDepth, 1);
  const undone = readFrame(send(editor, "undo", 1100));
  assert.equal(undone.editStart, up.editStart);
  assert.equal(undone.editText, DOC.slice(up.editStart, up.editStart + up.editDel));
});

test("a Grip's release carries the timeline's move count, and one made before a move the editor heard of is dropped and listed", async () => {
  const { editor, runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  send(runner, "liveevent", down(handle, 400, 500));
  send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500));
  send(runner, "liveframe", 1016);
  const up = readFrame(send(runner, "liveevent", at(EVENT.POINTER_UP, handle, 500, 500)));
  assert.equal(up.editMoves, 0, "no move of the timeline yet");
  // a release described against another move count than the editor core has heard of changes no text
  const dropped = readFrame(send(editor, "commit", up.editStart, up.editDel, up.editText, up.textHash, up.editMoves + 1, 1000));
  assert.equal(dropped.hasEdit, false);
  const kept = readFrame(send(editor, "commit", up.editStart, up.editDel, up.editText, up.textHash, up.editMoves, 1001));
  assert.ok(kept.hasEdit, "the text was not touched, so the true release still applies");
});

test("a commit for text that has changed since the drag began is refused, and the answer is a frame (the core lists it as H012), not silence", async () => {
  const { editor, runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  send(runner, "liveevent", down(handle, 400, 500));
  send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500));
  send(runner, "liveframe", 1016);
  const up = readFrame(send(runner, "liveevent", at(EVENT.POINTER_UP, handle, 500, 500)));
  send(editor, "edit", 0, 0, "\n", 900);
  const answer = send(editor, "commit", up.editStart, up.editDel, up.editText, up.textHash, up.editMoves, 1000);
  assert.notEqual(answer, -2, "the refusal is a frame that lists it, not nothing");
  assert.equal(readFrame(answer).hasEdit, false, "nothing is written");
});

test("a cancel for a handle the view no longer holds takes the preview back, and nothing is committed", async () => {
  const { runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  send(runner, "liveevent", down(handle, 400, 500));
  send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 600, 500));
  send(runner, "liveframe", 1032);
  const gone = readFrame(send(runner, "liveevent", encodeEvent({ node: 987654321, target: 987654321, kind: EVENT.POINTER_CANCEL, pointer: 1 })));
  assert.ok(!gone.hasEdit);
  assert.ok(gone.patches.length > 0, "the view is drawn again as it was");
  assert.equal(send(runner, "liveframe", 1048), 0, "no drag is left to preview: the frame has nothing to say");
});

test("another pointer's release neither commits nor ends the drag", async () => {
  const { runner, send } = await opened();
  const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
  const pressed = readFrame(send(runner, "liveevent", down(handle, 400, 500)));
  const other = readFrame(send(runner, "liveevent", at(EVENT.POINTER_UP, handle, 900, 500, 2)));
  assert.ok(!other.hasEdit);
  const moved = readFrame(send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500)));
  // FRAMES is said when the want changes: the drag still holds them on, and the other pointer's release turned none off
  const said = [pressed, other, moved].flatMap((f) => requestsOf(f)).filter((r) => r.kind === REQUEST.FRAMES);
  assert.deepEqual(said.map((r) => r.a), [1], "the frames the drag asked for stay on");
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

test("a panel among the views draws once the page has measured its strings", async () => {
  const { runner, send } = await opened();
  const panel = readFrame(send(runner, "liveshow", 0));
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

test("a release the page says is off the page cancels; the same release with no viewport, or inside it, commits", async () => {
  const page = (right) => encodeSeen({ viewport: { left: 0, top: 0, right, bottom: 1000 } });
  const drag = async (op, release) => {
    const { runner, send } = await opened();
    const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
    send(runner, "liveevent", down(handle, 400, 500));
    send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500));
    send(runner, "liveframe", 1064);
    return readFrame(send(runner, op, ...release(handle)));
  };
  const up = (handle) => at(EVENT.POINTER_UP, handle, 900, 500);
  assert.ok((await drag("liveevent", (h) => [up(h)])).hasEdit, "no viewport reported");
  assert.ok((await drag("liveeventseen", (h) => [up(h), page(1000)])).hasEdit, "inside the 1000 pixel page");
  assert.ok((await drag("liveeventseen", (h) => [up(h), page(800)])).hasEdit === false, "off the 800 pixel page");
});

// A release's Seen comes from the page: bytes that are short, not finite or backwards must be read as an event alone or
// judged, never panic the core (a wasm panic restarts it).
test("a release with a short, empty, non-finite or backwards Seen is answered, and the core goes on", async () => {
  const box = (l, t, r, b) => encodeSeen({ viewport: { left: l, top: t, right: r, bottom: b } });
  const good = box(0, 0, 800, 1000);
  const odd = [new Uint8Array(0), good.slice(0, 3), good.slice(0, good.length - 1), box(NaN, 0, 800, 1000), box(800, 1000, 0, 0), box(-Infinity, -Infinity, Infinity, Infinity), new Uint8Array(good.length + 7).fill(0xff)];
  for (const [i, seen] of odd.entries()) {
    const { runner, send } = await opened();
    const handle = listeners(readFrame(send(runner, "liveshow", 0)), EVENT.POINTER_DOWN)[0];
    send(runner, "liveevent", down(handle, 400, 500));
    send(runner, "liveevent", at(EVENT.POINTER_MOVE, handle, 500, 500));
    send(runner, "liveframe", 1080);
    const up = readFrame(send(runner, "liveeventseen", at(EVENT.POINTER_UP, handle, 900, 500), seen));
    assert.ok(up, `case ${i} is answered`);
    assert.ok(send(runner, "liveframe", 1096) !== undefined, `case ${i}: the core goes on`);
  }
});
