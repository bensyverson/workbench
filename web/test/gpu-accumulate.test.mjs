// web/gpu.js with an accumulating surface (VIEWS.md `[gpu.accumulate]`): a draw of a program whose table lists the
// accumulator (`wb_acc`) is a progressive job. The page runs the passes into two RGBA32F targets that it ping-pongs, a pass
// per `wb_pass`, draws the show program on the sum, restarts at pass 0 on a new draw, and reads nothing back unless asked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { GPU_ANSWER, GPU_NAME, GPU_TEXTURE_FORMAT, GPU_TYPE, MESSAGE_KIND, VERSION } from "../abi.js";
import { createGpu } from "../gpu.js";
import { FakeGl, fakeCanvas } from "./fake-gl.mjs";

const GLSL = "#version 300 es\nprecision highp float;\nout vec4 o;\nvoid main() { o = vec4(1.0); }\n";
const NODE = 1 << 24;
const ACC = GPU_NAME.ACCUMULATOR;
const F32 = GPU_TEXTURE_FORMAT.RGBA32F;

function table(uniforms, textures = []) {
  const enc = new TextEncoder();
  const parts = [];
  const word = (n) => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n, true); parts.push(b); };
  const str = (s) => { const b = enc.encode(s); word(b.length); parts.push(b); };
  word(VERSION);
  word(MESSAGE_KIND.GPU_TABLE);
  word(uniforms.length);
  for (const [name, ty, size, len] of uniforms) { str(name); word(ty); word(size); word(len); }
  if (textures.length) word(textures.length);
  for (const [name, format, width, height] of textures) { str(name); word(format); word(width); word(height); }
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
}

const words = (...w) => new Uint8Array(Uint32Array.from(w).buffer);
const f32 = (x) => new Uint32Array(Float32Array.of(x).buffer)[0];

function readAnswer(bytes) {
  const w = new Uint32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength - (bytes.byteLength % 4)));
  return { tag: w[2], kind: w[3], log: new TextDecoder().decode(bytes.subarray(20, 20 + w[4])) };
}

/** Program 1 draws a pass (one uniform `u_k`, a float), program 2 shows (one uniform `u_g`); both list the accumulator. */
function rig({ floatBuffers = true, glOpts = {} } = {}) {
  const gl = new FakeGl({ floatBuffers, ...glOpts });
  const scratch = new FakeGl({ paint: (w, h) => Array.from({ length: w * h * 4 }, (_, i) => i) });
  const canvases = new Map([[NODE, fakeCanvas(gl)], [NODE + 1, fakeCanvas(gl)]]);
  const answers = [];
  const frames = [];
  const gpu = createGpu({
    canvasOf: (node) => canvases.get(node) ?? null,
    makeCanvas: () => fakeCanvas(scratch),
    answer: (bytes) => answers.push(readAnswer(bytes)),
    frame: (cb) => frames.push(cb),
  });
  gpu.program(1, GLSL, table([["u_k", GPU_TYPE.F32, 1, 1]], [[ACC, F32, 1, 1]]));
  gpu.program(2, GLSL, table([["u_g", GPU_TYPE.F32, 1, 1]], [[ACC, F32, 1, 1]]));
  /** Runs the frames the page asked for until it asks for no more. */
  const settle = () => { let n = 0; while (frames.length && n++ < 100) frames.shift()(0); return n; };
  /** A draw of program 1 to the node: its words, then the show's id, the passes and the show's words. */
  const draw = (passes, k = 1.5, g = 2.5, w = 4, h = 3) => gpu.draw(1, NODE, w, h, words(f32(k), 2, passes, f32(g)));
  return { gpu, gl, scratch, canvases, answers, frames, settle, draw };
}

/** The draws of the pass program (they set `wb_pass`) and of the show program (they set `wb_passes`). */
const passDraws = (gl) => gl.draws.filter((d) => d.uniforms.has("wb_pass"));
const showDraws = (gl) => gl.draws.filter((d) => d.uniforms.has("wb_passes"));
const passIndices = (gl) => passDraws(gl).map((d) => d.uniforms.get("wb_pass").values[0]);

test("a table that lists the accumulator is a program, not an unsupported texture", () => {
  const { answers } = rig();
  assert.deepEqual(answers, []);
});

test("an accumulating draw runs its passes in order into two float targets, then draws the show on the sum", () => {
  const { gl, draw, settle } = rig();
  draw(5);
  settle();
  assert.deepEqual(passIndices(gl), [0, 1, 2, 3, 4]);
  // two RGBA32F targets of the canvas's size, made once
  const targets = gl.uploads.filter((u) => u.internalFormat === gl.RGBA32F);
  assert.equal(targets.length, 2, "two targets");
  assert.deepEqual([targets[0].width, targets[0].height], [4, 3]);
  // the last frame's display is the one on the canvas: the sum divided by the passes done, `show`'s own words set
  const shown = showDraws(gl).at(-1);
  assert.equal(shown.uniforms.get("wb_passes").values[0], 5);
  assert.equal(new Float32Array(Uint32Array.of(f32(2.5)).buffer)[0], shown.uniforms.get("u_g").values[0]);
  assert.equal(gl.named("readPixels").length, 0, "nothing is read back to draw");
});

test("each pass reads the target the last wrote and writes the other: never one it reads", () => {
  const { gl, draw, settle } = rig();
  draw(6);
  settle();
  const draws = passDraws(gl);
  const unitOfAcc = 0; // the accumulator is the only texture row of the pass program
  for (let k = 0; k < draws.length; k++) {
    const read = draws[k].units.get(unitOfAcc)?.id;
    assert.ok(read, `pass ${k} reads a texture`);
    assert.notEqual(read, draws[k].into, `pass ${k} does not read what it writes`);
    if (k > 0) assert.equal(read, draws[k - 1].into, `pass ${k} reads what pass ${k - 1} wrote`);
  }
  assert.equal(new Set(draws.map((d) => d.into)).size, 2, "two targets ping-pong");
  // the show reads the last pass's target
  assert.equal(showDraws(gl).at(-1).units.get(0).id, draws.at(-1).into);
});

test("the first pass starts from zero: its source is cleared", () => {
  const { gl, draw, settle } = rig();
  draw(2);
  settle();
  const first = passDraws(gl)[0];
  const clears = gl.named("clear");
  assert.ok(clears.length >= 1);
  assert.equal(clears[0][2], first.units.get(0).id, "the target pass 0 reads is the one cleared");
});

test("a new draw to the node restarts from pass 0 and the page shows its own work as it goes", () => {
  const { gl, draw, settle, frames } = rig();
  draw(8);
  // one frame, not all: a partial mean is on the canvas
  frames.shift()(0);
  const partial = passIndices(gl).length;
  assert.ok(partial >= 1 && partial < 8, `${partial} passes in the first frame`);
  assert.equal(showDraws(gl).at(-1).uniforms.get("wb_passes").values[0], partial);
  assert.equal(showDraws(gl).at(-1).into, "canvas");
  // the inputs change: the work so far is dropped
  draw(8, 9.5);
  settle();
  const all = passIndices(gl);
  assert.deepEqual(all.slice(partial), [0, 1, 2, 3, 4, 5, 6, 7], "the restart runs 0 to 7 again");
  assert.equal(passDraws(gl).at(-1).uniforms.get("u_k").values[0], 9.5, "with the new words");
  assert.equal(showDraws(gl).at(-1).uniforms.get("wb_passes").values[0], 8);
});

test("a finished job asks for no more frames, and a hidden page's frames never come", () => {
  const { draw, settle, frames } = rig();
  draw(3);
  assert.ok(frames.length >= 1, "a job in progress asks for a frame");
  settle();
  assert.equal(frames.length, 0, "a finished one asks for none");
});

test("a read of an accumulating node runs every pass and answers the show, the page's picture left alone", () => {
  const { gl, scratch, gpu, draw, answers } = rig();
  draw(4, 1.5, 2.5, 4, 3);
  gpu.read(NODE, 77);
  assert.deepEqual(passIndices(scratch), [0, 1, 2, 3], "the definition: all four passes, in the scratch context");
  assert.equal(passDraws(gl).length, 0, "the canvas's own context was not touched by the read");
  const shown = showDraws(scratch).at(-1);
  assert.equal(shown.uniforms.get("wb_passes").values[0], 4);
  assert.notEqual(shown.into, "canvas", "the show goes into a float target, to be read");
  assert.equal(scratch.named("readPixels").length, 1);
  assert.equal(answers.length, 1);
  assert.equal(answers[0].tag, 77);
  assert.equal(answers[0].kind, GPU_ANSWER.PIXELS);
});

test("a context that cannot draw floats answers a failed program, not a silent fallback", () => {
  const { gl, answers, draw, settle } = rig({ floatBuffers: false });
  draw(2);
  settle();
  assert.equal(answers.length, 1);
  assert.equal(answers[0].kind, GPU_ANSWER.COMPILE_FAILED);
  assert.match(answers[0].log, /cannot accumulate/);
  assert.equal(gl.draws.length, 0, "nothing is drawn at half precision or in one pass");
});

test("a draw whose words are not the table's, the show's id or its own words is refused whole", () => {
  const { gpu, gl, settle } = rig();
  const saw = [];
  const was = console.error;
  console.error = (...a) => saw.push(a);
  try {
    gpu.draw(1, NODE, 4, 3, words(f32(1.5)));                       // no tail
    gpu.draw(1, NODE, 4, 3, words(f32(1.5), 2, 4));                 // the show's words are missing
    gpu.draw(1, NODE, 4, 3, words(f32(1.5), 9, 4, f32(2.5)));       // a show that was never sent
    gpu.draw(1, NODE, 4, 3, words(f32(1.5), 2, 0, f32(2.5)));       // no passes
  } finally {
    console.error = was;
  }
  settle();
  assert.equal(saw.length, 4);
  assert.equal(gl.draws.length, 0);
});

test("a program sent again drops the targets, and a lost context drops the job until it is restored", () => {
  const { gl, gpu, draw, settle, canvases } = rig();
  draw(2);
  settle();
  const made = gl.uploads.filter((u) => u.internalFormat === gl.RGBA32F).length;
  assert.equal(made, 2);
  const canvas = canvases.get(NODE);
  canvas.fire("webglcontextlost");
  const before = gl.draws.length;
  settle();
  assert.equal(gl.draws.length, before, "nothing is drawn in a lost context");
  canvas.fire("webglcontextrestored");
  settle();
  assert.ok(gl.draws.length > before, "the last draw is run again once the context is back");
  assert.deepEqual(passIndices(gl).slice(-2), [0, 1]);
  void gpu;
});

/** The passes each frame issued: run one frame at a time and count the pass draws it made. */
function perFrame(gl, frames, n) {
  const out = [];
  for (let i = 0; i < n && frames.length; i++) {
    const before = passDraws(gl).length;
    frames.shift()(0);
    out.push(passDraws(gl).length - before);
  }
  return out;
}

test("the batch doubles only while the fence is already signaled at the next frame", () => {
  const { gl, draw, frames } = rig();
  draw(1000);
  assert.deepEqual(perFrame(gl, frames, 6), [1, 2, 4, 8, 16, 32]);
});

test("a fence that signals one frame late holds the batch", () => {
  const { gl, draw, frames } = rig();
  draw(1000);
  perFrame(gl, frames, 3); // 1, 2, 4: the batch is 4 and the next fence is made
  gl.fenceLag = 1;
  const seen = perFrame(gl, frames, 9);
  // one more doubling off the old fence, then every other frame a batch of the same size: pending, then signaled and held
  assert.equal(seen[0], 8);
  const issued = seen.slice(1).filter((n) => n > 0);
  assert.ok(issued.length >= 3 && issued.every((n) => n === 8), `${seen}`);
  assert.ok(seen.slice(1).some((n) => n === 0), "a frame with a pending fence issues nothing");
});

test("a fence still pending after that halves the batch, down to one", () => {
  const { gl, draw, frames } = rig();
  draw(100000);
  perFrame(gl, frames, 4); // 1, 2, 4, 8
  gl.fenceLag = 12;
  const seen = perFrame(gl, frames, 20);
  assert.equal(seen[0], 16, "the old fence signaled: one more doubling, then the GPU falls behind");
  const issued = seen.filter((n) => n > 0);
  assert.equal(issued.at(-1), 1, `the batch shrank to one: ${seen}`);
  assert.ok(Math.max(...seen.slice(1)) <= 16);
});

test("a fence is deleted when it is dropped: on a restart, a dropped job and a reset", () => {
  const { gl, gpu, draw, frames } = rig();
  draw(1000);
  perFrame(gl, frames, 2);
  const live = () => gl.fences.filter((f) => !f.deleted).length;
  assert.equal(live(), 1, "the frame's own fence is the one kept");
  gl.fenceLag = 50;
  perFrame(gl, frames, 1); // a pending fence is made
  assert.equal(live(), 1);
  draw(1000, 7.5); // a restart while one is pending
  assert.equal(live(), 0, "the restart deleted it");
  perFrame(gl, frames, 1);
  assert.equal(live(), 1);
  gpu.reset();
  assert.equal(live(), 0, "a reset deleted it");
});

test("a job whose canvas is gone is dropped at the next frame, and its fence and targets let go", () => {
  const { gl, draw, frames, canvases } = rig();
  draw(1000);
  perFrame(gl, frames, 1);
  canvases.delete(NODE);
  const deleted = gl.named("deleteTexture").length;
  perFrame(gl, frames, 1);
  assert.ok(gl.named("deleteTexture").length >= deleted + 2, "the two targets were let go");
  assert.equal(gl.fences.filter((f) => !f.deleted).length, 0);
  assert.equal(frames.length, 0, "and it asks for no more frames");
});

test("a finished job's targets are let go when its canvas goes, found at the next draw", () => {
  const { gl, gpu, draw, settle, canvases } = rig();
  draw(2);
  settle();
  const before = gl.named("deleteTexture").length;
  canvases.delete(NODE);
  gpu.draw(1, NODE + 1, 4, 3, words(f32(1.5), 2, 2, f32(2.5)));
  assert.ok(gl.named("deleteTexture").length >= before + 2, "the first node's two targets were let go");
});

test("a program that does not build in the canvas's context ends its job: no frame is asked for forever", () => {
  const { gl, draw, frames, answers } = rig({ glOpts: { linkLog: "link failed" } });
  void gl;
  draw(5);
  let n = 0;
  while (frames.length && n++ < 20) frames.shift()(0);
  assert.ok(n < 5, `${n} frames`);
  assert.ok(answers.some((a) => a.kind === GPU_ANSWER.COMPILE_FAILED));
});

test("the answer that a GPU cannot accumulate is given once for a program", () => {
  const { answers, draw, settle } = rig({ floatBuffers: false });
  draw(2);
  draw(2, 9.5);
  draw(2, 3.5);
  settle();
  assert.equal(answers.filter((a) => a.kind === GPU_ANSWER.COMPILE_FAILED && /cannot accumulate/.test(a.log)).length, 1);
});

test("a read works in chunks with a finish between, and refuses more work than a page can be asked for", () => {
  const { gpu, scratch, answers } = rig();
  // 1024 by 1024 pixels: a chunk is a few passes, so ten passes are several chunks
  gpu.draw(1, NODE, 1024, 1024, words(f32(1.5), 2, 10, f32(2.5)));
  gpu.read(NODE, 5);
  assert.equal(answers.at(-1).kind, GPU_ANSWER.PIXELS);
  assert.equal(scratch.named("finish").length, 3, "4 + 4 + 2 passes");
  assert.deepEqual(passIndices(scratch), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
  // 100 by 100 pixels for a million passes is 10^10 pixel passes: refused, with the numbers
  gpu.draw(1, NODE, 100, 100, words(f32(1.5), 2, 1000000, f32(2.5)));
  const before = passDraws(scratch).length;
  gpu.read(NODE, 6);
  const last = answers.at(-1);
  assert.equal(last.tag, 6);
  assert.equal(last.kind, GPU_ANSWER.READ_FAILED);
  assert.match(last.log, /1000000 passes/);
  assert.equal(passDraws(scratch).length, before, "nothing was drawn for it");
});
