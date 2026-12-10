// An image node's pixels (VIEWS.md `[image.node]`): OP.PIXELS sizes the node's canvas and draws the frame's bytes with
// putImageData, once for each patch. The pixels are the frame's blob: the page reads them in place and keeps none.
import { test } from "node:test";
import assert from "node:assert/strict";
import { OP, PATCH_ARGS, VIEW_NODE_BASE } from "../abi.js";
import { createDom } from "../dom.js";
import { installViewDom } from "./view-dom.mjs";

const A = VIEW_NODE_BASE;

/** A frame: a canvas made, then each of `drawn` as a PIXELS patch over the same blob. */
function frameOf(drawn, { create = true } = {}) {
  const words = [];
  if (create) words.push(OP.CREATE, A, 0, 0, 0, 6);
  const chunks = [];
  let at = 6;
  for (const { width, height, bytes } of drawn) {
    words.push(OP.PIXELS, A, width, height, at, bytes.length);
    chunks.push(bytes);
    at += bytes.length;
  }
  const blob = new Uint8Array(at);
  blob.set(new TextEncoder().encode("canvas"), 0);
  let o = 6;
  for (const c of chunks) {
    blob.set(c, o);
    o += c.length;
  }
  const dec = new TextDecoder();
  return { patches: Uint32Array.from(words), blob, str: (off, len) => dec.decode(blob.subarray(off, off + len)) };
}

function rig() {
  const { doc, root } = installViewDom();
  /** @type {{ width: number, height: number, data: number[], x: number, y: number }[]} */
  const puts = [];
  const create = doc.createElement;
  doc.createElement = (tag) => {
    const el = create(tag);
    if (tag === "canvas") {
      el.getContext = (kind) => {
        assert.equal(kind, "2d");
        return { putImageData: (img, x, y) => puts.push({ width: img.width, height: img.height, data: [...img.data], x, y }) };
      };
    }
    return el;
  };
  globalThis.ImageData ??= class {
    constructor(data, width, height) {
      Object.assign(this, { data, width, height });
    }
  };
  const dom = createDom(root, { event() {}, mountEditor() {}, view() {} });
  return { dom, puts, root };
}

test("PIXELS has five argument words", () => {
  assert.equal(PATCH_ARGS[OP.PIXELS - 1], 5);
});

test("a pixels patch sizes the canvas and draws its bytes at the origin", () => {
  const { dom, puts, root } = rig();
  const bytes = Uint8Array.from([255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 8, 7, 6, 1, 2, 3, 4, 5, 6, 7, 8]);
  dom.apply(frameOf([{ width: 3, height: 2, bytes }]));
  assert.equal(puts.length, 1);
  assert.deepEqual([puts[0].width, puts[0].height, puts[0].x, puts[0].y], [3, 2, 0, 0]);
  assert.deepEqual(puts[0].data, [...bytes]);
  const canvas = root.childNodes[0];
  assert.equal(canvas.width, 3);
  assert.equal(canvas.height, 2);
});

test("two pixels patches in a frame draw twice, and the page keeps no copy of the first", () => {
  const { dom, puts } = rig();
  dom.apply(frameOf([{ width: 1, height: 1, bytes: Uint8Array.from([1, 2, 3, 4]) }]));
  dom.apply(frameOf([{ width: 1, height: 1, bytes: Uint8Array.from([5, 6, 7, 8]) }], { create: false }));
  assert.deepEqual(puts.map((p) => p.data), [[1, 2, 3, 4], [5, 6, 7, 8]]);
});

test("a pixels patch on a node that is not a canvas is ignored, not thrown", () => {
  const { dom, puts } = rig();
  dom.apply({
    patches: Uint32Array.from([OP.CREATE, A, 0, 0, 0, 3, OP.PIXELS, A, 1, 1, 3, 4]),
    blob: Uint8Array.from([100, 105, 118, 1, 2, 3, 4]),
    str: () => "div",
  });
  assert.equal(puts.length, 0);
});

// review probes (revi87): a patch whose range or size the blob does not make is refused, never read past the blob
/** A frame whose blob is the first `blobLen` bytes of a larger buffer, so a range past it is still inside the buffer. */
function pastBlob(words, blobLen) {
  const buf = new ArrayBuffer(blobLen + 64);
  const blob = new Uint8Array(buf, 0, blobLen);
  new TextEncoder().encodeInto("canvas", blob);
  return { patches: Uint32Array.from([OP.CREATE, A, 0, 0, 0, 6, ...words]), blob, str: () => "canvas" };
}

test("a pixels range that runs past the blob is refused and draws nothing", () => {
  const { dom, puts } = rig();
  assert.throws(() => dom.apply(pastBlob([OP.PIXELS, A, 1, 1, 6, 4], 8)), /malformed frame/);
  assert.equal(puts.length, 0);
});

test("a pixels size its bytes do not make is refused", () => {
  const { dom, puts } = rig();
  assert.throws(() => dom.apply(pastBlob([OP.PIXELS, A, 2, 2, 6, 4], 10)), /malformed frame/);
  assert.throws(() => dom.apply(pastBlob([OP.PIXELS, A, 0, 3, 6, 0], 6)), /malformed frame/);
  assert.equal(puts.length, 0);
});

test("a pixels patch of one pixel exactly at the end of the blob draws", () => {
  const { dom, puts } = rig();
  dom.apply(pastBlob([OP.PIXELS, A, 1, 1, 6, 4], 10));
  assert.equal(puts.length, 1);
});
