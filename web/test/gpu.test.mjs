// web/gpu.js against a recording fake of the browser's WebGL2 context (fake-gl.mjs): a program is compiled once for each
// context and kept by id, its uniforms are set by the table's generic rule, a draw is one full-screen triangle to the
// node's canvas, a read draws the same job to a float framebuffer and reads it back, and a program that does not build
// is answered with its log. The messages are the core's (`wb_abi::GpuTable`, `GpuAnswer`): fixtures hold both writers to
// one set of bytes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { GPU_ANSWER, GPU_TYPE, MESSAGE_KIND, VERSION, encodeGpuAnswer, readGpuTable } from "../abi.js";
import { createGpu } from "../gpu.js";
import { FakeGl, fakeCanvas } from "./fake-gl.mjs";

const GLSL = "#version 300 es\nprecision highp float;\nout vec4 o;\nvoid main() { o = vec4(1.0); }\n";
const LOST_CONTEXT = "the browser lost the GPU context: the program may be too heavy for this GPU, or the page holds too many WebGL canvases";
const hexOf = (bytes) => [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
const fixture = (name) => readFileSync(new URL(`./fixtures/${name}`, import.meta.url), "utf8").trim();

/** A table as the core writes it: `[name, type, size, len]` for each uniform. */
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

/** Words as the blob holds them: little-endian bytes, at whatever offset. */
const words = (...ws) => new Uint8Array(Uint32Array.from(ws).buffer);
const f32 = (x) => new Uint32Array(Float32Array.of(x).buffer)[0];

/** An answer's parts, read the way the core reads them. */
function readAnswer(bytes) {
  const w = new Uint32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength - (bytes.byteLength % 4)));
  const kind = w[3];
  if (kind === GPU_ANSWER.PIXELS) return { tag: w[2], kind, width: w[4], height: w[5], data: [...new Float32Array(w.buffer, 28, w[6])] };
  return { tag: w[2], kind, log: new TextDecoder().decode(bytes.subarray(20, 20 + w[4])) };
}

function rig({ gl = new FakeGl(), scratch = new FakeGl(), canvases = new Map(), refuse = false, moreScratches = [] } = {}) {
  const answers = [];
  const made = [];
  const gpu = createGpu({
    canvasOf: (node) => canvases.get(node) ?? null,
    makeCanvas: () => { const c = fakeCanvas(made.length && moreScratches.length ? moreScratches.shift() : scratch, { refuse }); made.push(c); return c; },
    answer: (bytes) => answers.push(readAnswer(bytes)),
  });
  return { gpu, gl, scratch, answers, made, canvases };
}

const NODE = 1 << 24;

test("the messages are the bytes the core writes: a table reads back, and an answer is what the core decodes", () => {
  const read = readGpuTable(Uint8Array.from(fixture("gpu-table-bytes.hex").match(/../g), (h) => parseInt(h, 16)));
  assert.deepEqual(read.uniforms, [
    { name: "u_t", ty: GPU_TYPE.F32, size: 1, len: 1 },
    { name: "u_pts", ty: GPU_TYPE.F32, size: 2, len: 3 },
    { name: "u_n", ty: GPU_TYPE.I32, size: 3, len: 1 },
    { name: "u_mask", ty: GPU_TYPE.U32, size: 4, len: 2 },
  ]);
  assert.deepEqual(read.textures, [], "a table without textures ends after its uniforms");
  const pixels = encodeGpuAnswer({ tag: 5, kind: GPU_ANSWER.PIXELS, width: 2, height: 1, data: Float32Array.of(0, 0.25, 0.5, 1, -1.5, 2, 3, 4) });
  assert.equal(hexOf(pixels), fixture("gpu-answer-bytes.hex"));
  const failed = encodeGpuAnswer({ tag: 3, kind: GPU_ANSWER.COMPILE_FAILED, log: "0:4: 'x' : undeclared identifier\n" });
  assert.equal(hexOf(failed), fixture("gpu-failed-bytes.hex"));
  assert.throws(() => readGpuTable(table([["u", 9, 1, 1]])), /type 9/);
  assert.throws(() => readGpuTable(table([["u", GPU_TYPE.F32, 5, 1]])), /size 5/);
  assert.throws(() => readGpuTable(new Uint8Array(8)), /another version|ends early/);
});

test("a program is built once: both stages compiled, linked, and the stages let go", () => {
  const { gpu, scratch, answers } = rig();
  gpu.program(3, GLSL, table([]));
  assert.deepEqual(answers, [], "a program that builds says nothing");
  const build = new Set(["createShader", "shaderSource", "compileShader", "getShaderParameter", "createProgram", "attachShader", "linkProgram", "getProgramParameter", "deleteShader"]);
  assert.deepEqual(scratch.calls.filter((c) => build.has(c[0])).map((c) => c[0]), [
    "createShader", "shaderSource", "compileShader", "getShaderParameter",
    "createShader", "shaderSource", "compileShader", "getShaderParameter",
    "createProgram", "attachShader", "attachShader", "linkProgram", "getProgramParameter", "deleteShader", "deleteShader",
  ]);
  const sources = scratch.named("shaderSource");
  assert.match(sources[0][2], /^#version 300 es/, "the vertex stage is the page's own");
  assert.match(sources[0][2], /gl_VertexID/, "a triangle with no buffers");
  assert.equal(sources[1][2], GLSL, "the core's text goes through as it is");
});

test("a program that does not compile or link is answered with the browser's log, under its id", () => {
  const compile = rig({ scratch: new FakeGl({ compileLogs: { fragment: "0:4: 'x' : undeclared identifier\n" } }) });
  compile.gpu.program(8, GLSL, table([]));
  assert.deepEqual(compile.answers, [{ tag: 8, kind: GPU_ANSWER.COMPILE_FAILED, log: "0:4: 'x' : undeclared identifier\n" }]);
  assert.equal(compile.scratch.named("createProgram").length, 0, "no link after a stage failed");
  assert.ok(compile.scratch.named("deleteShader").length >= 1, "what was made is let go");
  const link = rig({ scratch: new FakeGl({ linkLog: "varying mismatch" }) });
  link.gpu.program(9, GLSL, table([]));
  assert.deepEqual(link.answers, [{ tag: 9, kind: GPU_ANSWER.COMPILE_FAILED, log: "varying mismatch" }]);
  assert.equal(link.scratch.named("deleteProgram").length, 1);
  // a draw of a program that did not build draws nothing
  const node = fakeCanvas(link.gl);
  link.canvases.set(NODE, node);
  link.gpu.draw(9, NODE, 4, 4, words());
  assert.equal(link.gl.named("drawArrays").length, 0);
});

test("a lost context under a build says the browser lost it, and the build is retried once on a fresh canvas", () => {
  const first = new FakeGl({ lost: true });
  const again = new FakeGl({ lost: true });
  const { gpu, answers, made } = rig({ scratch: first, moreScratches: [again] });
  gpu.program(3, GLSL, table([]));
  assert.deepEqual(answers, [{ tag: 3, kind: GPU_ANSWER.COMPILE_FAILED, log: LOST_CONTEXT }], "said once, as the browser's doing, not the program's");
  assert.equal(made.length, 2, "the build is retried on a fresh canvas");
  assert.ok(first.named("createProgram").length === 0 && again.named("createProgram").length === 0, "no link is asked of a lost context");
  assert.ok(again.named("createShader").length >= 1, "the retry tried the build in the fresh context");
});

test("a lost context whose retry builds is a working program, and the fresh context checks the next one", () => {
  const fresh = new FakeGl();
  const { gpu, gl, canvases, answers, made } = rig({ scratch: new FakeGl({ lost: true }), moreScratches: [fresh] });
  gpu.program(3, GLSL, table([]));
  assert.deepEqual(answers, [], "a program that builds on the retry says nothing");
  assert.equal(fresh.named("createProgram").length, 1);
  assert.equal(made.length, 2, "the retry is one fresh canvas");
  gpu.program(4, GLSL, table([]));
  assert.equal(made.length, 2, "the fresh context is the checking one now, no second retry");
  assert.equal(fresh.named("createProgram").length, 2);
  canvases.set(NODE, fakeCanvas(gl));
  gpu.draw(3, NODE, 4, 4, words());
  assert.equal(gl.named("drawArrays").length, 1, "the program draws");
});

test("an empty log with the context there is the page's own text, and earns no retry", () => {
  const { gpu, answers, made } = rig({ scratch: new FakeGl({ compileLogs: { fragment: "" } }) });
  gpu.program(3, GLSL, table([]));
  assert.deepEqual(answers, [{ tag: 3, kind: GPU_ANSWER.COMPILE_FAILED, log: "the program did not compile" }]);
  assert.equal(made.length, 1, "a context that is there does not earn a retry");
});

test("a driver's log goes through unchanged, the context lost or not", () => {
  const compile = rig({ scratch: new FakeGl({ compileLogs: { fragment: "0:4: 'x' : undeclared identifier\n" } }) });
  compile.gpu.program(1, GLSL, table([]));
  assert.deepEqual(compile.answers, [{ tag: 1, kind: GPU_ANSWER.COMPILE_FAILED, log: "0:4: 'x' : undeclared identifier\n" }]);
  const link = rig({ scratch: new FakeGl({ linkLog: "varying mismatch" }) });
  link.gpu.program(2, GLSL, table([]));
  assert.deepEqual(link.answers, [{ tag: 2, kind: GPU_ANSWER.COMPILE_FAILED, log: "varying mismatch" }]);
  const lost = rig({ scratch: new FakeGl({ lost: true, compileLogs: { vertex: "0:1: 'x': syntax error\n" } }) });
  lost.gpu.program(3, GLSL, table([]));
  assert.deepEqual(lost.answers, [{ tag: 3, kind: GPU_ANSWER.COMPILE_FAILED, log: "0:1: 'x': syntax error\n" }], "the driver said something, so that is the answer");
  assert.equal(lost.made.length, 1, "and a log earned no retry");
});

test("no WebGL2 is a failed program, said once with why", () => {
  const { gpu, answers } = rig({ refuse: true });
  gpu.program(1, GLSL, table([]));
  assert.equal(answers.length, 1);
  assert.equal(answers[0].kind, GPU_ANSWER.COMPILE_FAILED);
  assert.match(answers[0].log, /WebGL2/);
});

test("a draw sets the canvas size, builds the program for that canvas once, and draws one triangle", () => {
  const { gpu, gl, canvases, scratch } = rig();
  const canvas = fakeCanvas(gl);
  canvases.set(NODE, canvas);
  gpu.program(3, GLSL, table([]));
  gpu.draw(3, NODE, 64, 32, words());
  assert.deepEqual([canvas.width, canvas.height], [64, 32]);
  assert.equal(canvas.asked[0][0], "webgl2");
  assert.deepEqual(gl.named("viewport"), [["viewport", 0, 0, 64, 32]]);
  assert.deepEqual(gl.named("drawArrays"), [["drawArrays", gl.TRIANGLES, 0, 3]]);
  assert.equal(gl.named("createProgram").length, 1);
  gpu.draw(3, NODE, 64, 32, words());
  assert.equal(gl.named("createProgram").length, 1, "kept by id");
  assert.equal(gl.named("drawArrays").length, 2);
  assert.equal(canvas.asked.length, 1, "the context is asked for once");
  gpu.program(3, GLSL + "// changed\n", table([]));
  gpu.draw(3, NODE, 64, 32, words());
  assert.equal(gl.named("createProgram").length, 2, "the same id sent again is built again");
  assert.equal(gl.named("deleteProgram").length, 1, "and the old one let go");
  assert.equal(scratch.named("drawArrays").length, 0, "the check on the scratch canvas draws nothing");
});

test("a draw to a node that is not there, or that has no WebGL2, or of a program never sent, is dropped", () => {
  const { gpu, gl, canvases } = rig();
  gpu.program(3, GLSL, table([]));
  gpu.draw(3, NODE, 8, 8, words());
  gpu.draw(77, NODE, 8, 8, words());
  canvases.set(NODE, fakeCanvas(gl));
  gpu.draw(77, NODE, 8, 8, words());
  canvases.set(NODE + 1, fakeCanvas(gl, { refuse: true }));
  gpu.draw(3, NODE + 1, 8, 8, words());
  assert.equal(gl.named("drawArrays").length, 0);
});

test("each uniform is set by its type and size: uniform{1,2,3,4}{f,i,ui}v, an array in one call, the words read as that type", () => {
  const { gpu, gl, canvases } = rig();
  canvases.set(NODE, fakeCanvas(gl));
  gpu.program(1, GLSL, table([
    ["u_t", GPU_TYPE.F32, 1, 1],
    ["u_xy", GPU_TYPE.F32, 2, 1],
    ["u_pts", GPU_TYPE.F32, 3, 2],
    ["u_rgba", GPU_TYPE.F32, 4, 1],
    ["u_n", GPU_TYPE.I32, 1, 1],
    ["u_ij", GPU_TYPE.I32, 2, 2],
    ["u_ijk", GPU_TYPE.I32, 3, 1],
    ["u_ijkl", GPU_TYPE.I32, 4, 1],
    ["u_mask", GPU_TYPE.U32, 1, 1],
    ["u_uv", GPU_TYPE.U32, 2, 1],
    ["u_uvw", GPU_TYPE.U32, 3, 1],
    ["u_uvwx", GPU_TYPE.U32, 4, 2],
  ]));
  const minusOne = (-1) >>> 0;
  gpu.draw(1, NODE, 2, 2, words(
    f32(0.5),
    f32(1), f32(2),
    f32(1), f32(2), f32(3), f32(4), f32(5), f32(6),
    f32(0.25), f32(0.5), f32(0.75), f32(1),
    minusOne,
    1, 2, 3, 4,
    5, 6, 7,
    8, 9, 10, 11,
    12,
    0xffff_ffff, 1,
    2, 3, 4,
    1, 2, 3, 4, 5, 6, 7, 8,
  ));
  const set = (name) => gl.uniforms.get(name);
  assert.deepEqual(set("u_t"), { method: "uniform1fv", type: "Float32Array", values: Float32Array.of(0.5) });
  assert.deepEqual(set("u_xy").values, Float32Array.of(1, 2));
  assert.equal(set("u_xy").method, "uniform2fv");
  assert.equal(set("u_pts").method, "uniform3fv");
  assert.deepEqual(set("u_pts").values, Float32Array.of(1, 2, 3, 4, 5, 6), "an array is one call with every value");
  assert.equal(set("u_rgba").method, "uniform4fv");
  assert.deepEqual(set("u_n"), { method: "uniform1iv", type: "Int32Array", values: Int32Array.of(-1) });
  assert.deepEqual(set("u_ij").values, Int32Array.of(1, 2, 3, 4));
  assert.equal(set("u_ij").method, "uniform2iv");
  assert.equal(set("u_ijk").method, "uniform3iv");
  assert.equal(set("u_ijkl").method, "uniform4iv");
  assert.deepEqual(set("u_mask"), { method: "uniform1uiv", type: "Uint32Array", values: Uint32Array.of(12) });
  assert.deepEqual(set("u_uv").values, Uint32Array.of(0xffff_ffff, 1), "a high bit stays unsigned");
  assert.equal(set("u_uv").method, "uniform2uiv");
  assert.equal(set("u_uvw").method, "uniform3uiv");
  assert.equal(set("u_uvwx").method, "uniform4uiv");
  assert.deepEqual(set("u_uvwx").values, Uint32Array.of(1, 2, 3, 4, 5, 6, 7, 8));
  assert.ok(gl.calls.findIndex((c) => c[0] === "useProgram") < gl.calls.findIndex((c) => c[0] === "uniform1fv"), "the program is in use first");
  assert.ok(gl.calls.findIndex((c) => c[0] === "uniform1fv") < gl.calls.findIndex((c) => c[0] === "drawArrays"), "and the uniforms are set before the draw");
});

test("a uniform the program does not have is skipped, and a draw with too few words is refused whole", () => {
  const { gpu, gl, canvases } = rig();
  canvases.set(NODE, fakeCanvas(gl));
  gpu.program(1, GLSL, table([["missing", GPU_TYPE.F32, 1, 1], ["u_b", GPU_TYPE.F32, 1, 1]]));
  gpu.draw(1, NODE, 2, 2, words(f32(1), f32(2)));
  assert.deepEqual([...gl.uniforms.keys()], ["u_b"], "the location is null, so nothing is set for it");
  assert.equal(gl.named("drawArrays").length, 1);
  const saw = [];
  const was = console.error;
  console.error = (...a) => saw.push(a);
  try {
    gpu.draw(1, NODE, 2, 2, words(f32(1)));
  } finally {
    console.error = was;
  }
  assert.equal(gl.named("drawArrays").length, 1, "short words: no draw");
  assert.equal(saw.length, 1);
});

test("a read draws the last draw to that node into a float framebuffer, reads it, and answers the pixels under the read's tag", () => {
  const paint = (w, h, uniforms) => {
    const out = [];
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) out.push((x + 0.5) / w, (y + 0.5) / h, uniforms.get("u_k").values[0], 1);
    return out;
  };
  const { gpu, scratch, answers } = rig({ scratch: new FakeGl({ paint }) });
  gpu.program(2, GLSL, table([["u_k", GPU_TYPE.F32, 1, 1]]));
  gpu.draw(2, NODE, 4, 2, words(f32(0.5)));
  gpu.read(NODE, 41);
  const names = scratch.calls.map((c) => c[0]);
  for (const name of ["getExtension", "createTexture", "texImage2D", "createFramebuffer", "framebufferTexture2D", "checkFramebufferStatus", "viewport", "drawArrays", "readPixels"]) {
    assert.ok(names.includes(name), name);
  }
  assert.deepEqual(scratch.named("getExtension"), [["getExtension", "EXT_color_buffer_float"]]);
  assert.equal(scratch.named("texImage2D")[0][4], 4, "as wide as the draw");
  assert.equal(scratch.named("texImage2D")[0][3], scratch.RGBA32F);
  assert.deepEqual(scratch.named("readPixels"), [["readPixels", 0, 0, 4, 2, scratch.RGBA, scratch.FLOAT]]);
  assert.ok(names.indexOf("drawArrays") < names.indexOf("readPixels"), "read after the draw");
  assert.equal(answers.length, 1);
  const a = answers[0];
  assert.deepEqual([a.tag, a.kind, a.width, a.height], [41, GPU_ANSWER.PIXELS, 4, 2]);
  assert.equal(a.data.length, 4 * 2 * 4);
  assert.deepEqual(a.data.slice(0, 4), [0.125, 0.25, 0.5, 1], "the first pixel, bottom left: the uniform arrived");
  assert.deepEqual(a.data.slice(-4), [0.875, 0.75, 0.5, 1]);
  assert.equal(scratch.named("deleteTexture").length, 1, "what the read made is let go");
  assert.equal(scratch.named("deleteFramebuffer").length, 1);
  assert.equal(scratch.named("bindFramebuffer").at(-1)[1], null, "and the canvas is the target again");
});

test("a read is a failed read, with its reason, when there is no such draw, no float buffer, no complete framebuffer or too few words", () => {
  const noDraw = rig();
  noDraw.gpu.program(2, GLSL, table([]));
  noDraw.gpu.read(NODE, 7);
  assert.equal(noDraw.answers[0].kind, GPU_ANSWER.READ_FAILED);
  assert.equal(noDraw.answers[0].tag, 7);
  assert.match(noDraw.answers[0].log, /no draw/);

  const noFloat = rig({ scratch: new FakeGl({ floatBuffers: false }) });
  noFloat.gpu.program(2, GLSL, table([]));
  noFloat.gpu.draw(2, NODE, 2, 2, words());
  noFloat.gpu.read(NODE, 8);
  assert.deepEqual(noFloat.answers.map((a) => [a.tag, a.kind]), [[8, GPU_ANSWER.READ_FAILED]]);
  assert.match(noFloat.answers[0].log, /EXT_color_buffer_float/);

  const incomplete = rig({ scratch: new FakeGl({ framebufferStatus: 0x8cd6 }) });
  incomplete.gpu.program(2, GLSL, table([]));
  incomplete.gpu.draw(2, NODE, 2, 2, words());
  incomplete.gpu.read(NODE, 9);
  assert.match(incomplete.answers[0].log, /framebuffer/);
  assert.equal(incomplete.scratch.named("deleteFramebuffer").length, 1, "released even then");

  const short = rig();
  short.gpu.program(2, GLSL, table([["u_k", GPU_TYPE.F32, 1, 1]]));
  const was = console.error;
  console.error = () => {};
  try {
    short.gpu.draw(2, NODE, 2, 2, words());
  } finally {
    console.error = was;
  }
  short.gpu.read(NODE, 10);
  assert.deepEqual(short.answers.map((a) => a.kind), [GPU_ANSWER.READ_FAILED], "a draw that was refused is no draw to read");
});

test("a read of a program that did not build is a failed read; forgetting makes the page build again", () => {
  const { gpu, scratch, answers, canvases, gl } = rig({ scratch: new FakeGl({ linkLog: "bad" }) });
  canvases.set(NODE, fakeCanvas(gl));
  gpu.program(2, GLSL, table([]));
  answers.length = 0;
  gpu.draw(2, NODE, 2, 2, words());
  gpu.read(NODE, 3);
  assert.equal(answers.length, 1);
  assert.equal(answers[0].kind, GPU_ANSWER.READ_FAILED);
  assert.equal(scratch.named("readPixels").length, 0);

  const kept = rig();
  kept.canvases.set(NODE, fakeCanvas(kept.gl));
  kept.gpu.program(2, GLSL, table([]));
  kept.gpu.draw(2, NODE, 2, 2, words());
  kept.gpu.reset();
  kept.gpu.draw(2, NODE, 2, 2, words());
  assert.equal(kept.gl.named("drawArrays").length, 1, "after a restart the programs are gone until the core sends them again");
});
