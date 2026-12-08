// The "updating" mark (leaf UMQGmf and its design doc): while the run worker owes the page an
// answer past a quarter second, every host the editor core made that holds a subtree the run worker drew is marked
// `data-wb-updating` (host.css dims it and draws the mark), except the host of the gesture in flight; the drawing stays.
import { test } from "node:test";
import assert from "node:assert/strict";
import { OP, VIEW_NODE_BASE } from "../abi.js";
import { createDom } from "../dom.js";
import { installViewDom } from "./view-dom.mjs";

/** A frame holding `ops`, each `[opcode, ...args]` where a string argument goes in the blob. */
function frame(ops) {
  const enc = new TextEncoder();
  const chunks = [];
  let at = 0;
  const words = [];
  for (const [op, ...args] of ops) {
    words.push(op);
    for (const a of args) {
      if (typeof a === "string") {
        const b = enc.encode(a);
        words.push(at, b.length);
        chunks.push(b);
        at += b.length;
      } else words.push(a);
    }
  }
  const blob = new Uint8Array(at);
  let o = 0;
  for (const c of chunks) { blob.set(c, o); o += c.length; }
  const dec = new TextDecoder();
  return { patches: Uint32Array.from(words), str: (off, len) => dec.decode(blob.subarray(off, off + len)) };
}

const A = VIEW_NODE_BASE;

/** Three chrome hosts: two hold a subtree the run worker drew (the second holds the slider), the third only chrome. */
function page() {
  const { root } = installViewDom();
  const dom = createDom(root, { event() {}, mountEditor() {}, view() {} });
  dom.apply(frame([
    [OP.CREATE, 10, 0, 0, "div"], [OP.CREATE, 11, 0, 0, "div"], [OP.CREATE, 12, 0, 0, "div"],
    [OP.CREATE, 13, 12, 0, "p"],
  ]));
  dom.apply(frame([
    [OP.CREATE, A + 1, 10, 0, "svg"], [OP.CREATE, A + 2, 11, 0, "div"], [OP.CREATE, A + 3, A + 2, 0, "input"],
    // a run node straight under the page's root: the root is never marked
    [OP.CREATE, A + 4, 0, 0, "div"],
  ]));
  const marked = () => [0, 10, 11, 12].filter((id) => /** @type {any} */ (dom.nodeOf(id)).hasAttribute("data-wb-updating"));
  return { dom, marked };
}

test("busy marks every host of a run-drawn subtree but the gesture's, and not busy clears them all", () => {
  const { dom, marked } = page();
  assert.deepEqual(marked(), []);
  dom.updating(true, A + 3);
  assert.deepEqual(marked(), [10], "the slider's host stays unmarked: it is not stale, and the person is using it");
  assert.ok(dom.nodeOf(A + 1), "the drawing stays");
  dom.updating(false);
  assert.deepEqual(marked(), []);
});

test("with no gesture in flight (a settled text's run), every run-drawn host is marked", () => {
  const { dom, marked } = page();
  dom.updating(true);
  assert.deepEqual(marked(), [10, 11]);
  dom.updating(false);
  assert.deepEqual(marked(), []);
});

test("a gesture that moves to another host while the mark is on leaves that host unmarked (rev67d)", () => {
  const { dom, marked } = page();
  dom.updating(true, A + 3);
  assert.deepEqual(marked(), [10]);
  // the person lets go of the slider in host 11 and grabs the drawing in host 10: it is now the one in use
  dom.holdUpdating(A + 1);
  assert.deepEqual(marked(), [11], "the host being dragged is not dimmed, the one let go is again");
  dom.updating(false);
  dom.holdUpdating(A + 1);
  assert.deepEqual(marked(), [], "with the mark off a gesture marks nothing");
});
