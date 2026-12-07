// web/gpu.js against the three ways a request or a browser can be wrong (leaf LdgEgN): a draw built for another table, a
// context the browser took away, and a read of a size nothing should allocate.
import { test } from "node:test";
import assert from "node:assert/strict";
import { GPU_ANSWER, GPU_TYPE, MESSAGE_KIND, VERSION } from "../abi.js";
import { createGpu } from "../gpu.js";
import { FakeGl, fakeCanvas } from "./fake-gl.mjs";

const GLSL = "#version 300 es\nprecision highp float;\nout vec4 o;\nvoid main() { o = vec4(1.0); }\n";
const NODE = 1 << 24;

function table(uniforms) {
  const enc = new TextEncoder();
  const parts = [];
  const word = (n) => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n, true); parts.push(b); };
  word(VERSION);
  word(MESSAGE_KIND.GPU_TABLE);
  word(uniforms.length);
  for (const [name, ty, size, len] of uniforms) { const b = enc.encode(name); word(b.length); parts.push(b); word(ty); word(size); word(len); }
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
}
const words = (...ws) => new Uint8Array(Uint32Array.from(ws).buffer);
const f32 = (x) => new Uint32Array(Float32Array.of(x).buffer)[0];

function rig({ scratch = new FakeGl() } = {}) {
  const gl = new FakeGl();
  const canvas = fakeCanvas(gl);
  const canvases = new Map([[NODE, canvas]]);
  const answers = [];
  const scratches = [];
  const gpu = createGpu({
    canvasOf: (node) => canvases.get(node) ?? null,
    makeCanvas: () => { const c = fakeCanvas(scratch); scratches.push(c); return c; },
    answer: (bytes) => answers.push(bytes),
  });
  return { gpu, gl, canvas, scratch, scratches, answers };
}

/** Runs `f` with console.error held, and answers what it said. */
function quiet(f) {
  const saw = [];
  const was = console.error;
  console.error = (...a) => saw.push(a);
  try { f(); } finally { console.error = was; }
  return saw;
}

test("a draw with more words than the table needs is refused whole, as one with too few is", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([["u_a", GPU_TYPE.F32, 1, 1]]));
  assert.equal(quiet(() => gpu.draw(1, NODE, 2, 2, words(f32(1), f32(2)))).length, 1, "said once");
  assert.equal(gl.named("drawArrays").length, 0, "a draw built for another table reads wrong values, so it draws nothing");
  gpu.draw(1, NODE, 2, 2, words(f32(1)));
  assert.equal(gl.named("drawArrays").length, 1, "exactly the table's words draw");
});

test("a lost context stops the draws to its canvas and keeps the page from reaching for it; a restored one draws the last picture again", () => {
  const { gpu, gl, canvas } = rig();
  gpu.program(1, GLSL, table([["u_a", GPU_TYPE.F32, 1, 1]]));
  gpu.draw(1, NODE, 4, 4, words(f32(0.5)));
  assert.equal(gl.named("drawArrays").length, 1);
  assert.equal(gl.named("createProgram").length, 1);
  const lost = canvas.fire("webglcontextlost");
  assert.equal(lost.prevented, true, "the browser may only restore a context whose loss is prevented");
  gpu.draw(1, NODE, 4, 4, words(f32(0.75)));
  assert.equal(gl.named("drawArrays").length, 1, "nothing is drawn to a lost context");
  assert.equal(gl.named("createProgram").length, 1, "and nothing is built in it");
  canvas.fire("webglcontextrestored");
  assert.equal(gl.named("createProgram").length, 2, "the programs the context lost are built again");
  assert.equal(gl.named("drawArrays").length, 2, "and the last draw to its canvas is made again");
  assert.deepEqual([...gl.uniforms.get("u_a").values], [0.75], "with the newest words, the draw made while it was lost");
});

test("a lost context that never comes back leaves the page asking for nothing: a read of its node answers from the scratch context", () => {
  const { gpu, canvas, answers } = rig();
  gpu.program(1, GLSL, table([]));
  gpu.draw(1, NODE, 2, 2, words());
  canvas.fire("webglcontextlost");
  gpu.read(NODE, 4);
  assert.equal(answers.length, 1, "a read is answered, never dropped");
});

test("the scratch context lost is made again for the next check", () => {
  const { gpu, scratches } = rig();
  gpu.program(1, GLSL, table([]));
  assert.equal(scratches.length, 1);
  scratches[0].fire("webglcontextlost");
  gpu.program(2, GLSL, table([]));
  assert.equal(scratches.length, 2, "a new canvas checks the next program");
});

test("a read of a size nothing should allocate is a failed read, before anything is made", () => {
  const { gpu, scratch, answers } = rig();
  gpu.program(1, GLSL, table([]));
  gpu.draw(1, NODE, 100000, 100000, words());
  gpu.read(NODE, 9);
  assert.equal(answers.length, 1);
  assert.equal(scratch.named("createTexture").length, 0);
  assert.equal(scratch.named("readPixels").length, 0);
  const view = new DataView(answers[0].buffer, answers[0].byteOffset);
  assert.equal(view.getUint32(8, true), 9, "under the read's tag");
  assert.equal(view.getUint32(12, true), GPU_ANSWER.READ_FAILED);
});
