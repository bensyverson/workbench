// web/gpu.js and readGpuTable with textures: a table's texture rows follow its uniforms, a draw's texels follow its
// uniform words (one word for each RGBA8 texel, in table order), and the page makes each texture, binds it to the unit of
// its row's order, sets the sampler, and uploads only when the bytes changed. The table's bytes are the core's
// (`wb_abi::GpuTable`; the fixture holds both writers to one set).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { GPU_ANSWER, GPU_TEXTURE_FORMAT, GPU_TYPE, MESSAGE_KIND, VERSION, readGpuTable } from "../abi.js";
import { createGpu } from "../gpu.js";
import { FakeGl, fakeCanvas } from "./fake-gl.mjs";

const GLSL = "#version 300 es\nprecision highp float;\nout vec4 o;\nvoid main() { o = vec4(1.0); }\n";
const NODE = 1 << 24;
const RGBA8 = GPU_TEXTURE_FORMAT.RGBA8;

/** A table as the core writes it: `[name, type, size, len]` for each uniform, `[name, format, width, height]` for each texture. */
function table(uniforms, textures = [], { count, trailing = [] } = {}) {
  const enc = new TextEncoder();
  const parts = [];
  const word = (n) => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n, true); parts.push(b); };
  const str = (s) => { const b = enc.encode(s); word(b.length); parts.push(b); };
  word(VERSION);
  word(MESSAGE_KIND.GPU_TABLE);
  word(uniforms.length);
  for (const [name, ty, size, len] of uniforms) { str(name); word(ty); word(size); word(len); }
  if (count !== undefined || textures.length) word(count ?? textures.length);
  for (const [name, format, width, height] of textures) { str(name); word(format); word(width); word(height); }
  for (const w of trailing) word(w);
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
}

const f32 = (x) => new Uint32Array(Float32Array.of(x).buffer)[0];
/** A draw's bytes: the uniform words, then each texture's texels as the bytes they are. */
function draw(uniformWords, ...textures) {
  const parts = [new Uint8Array(Uint32Array.from(uniformWords).buffer), ...textures.map((t) => Uint8Array.from(t))];
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { out.set(p, at); at += p.length; }
  return out;
}
/** `n` texels, each four bytes counting up from `seed`. */
const texels = (n, seed = 0) => Array.from({ length: n * 4 }, (_, i) => (seed + i) & 255);

/** An answer's parts, read the way the core reads them (a failure's tag, kind and log). */
function readAnswer(bytes) {
  const w = new Uint32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength - (bytes.byteLength % 4)));
  return { tag: w[2], kind: w[3], log: new TextDecoder().decode(bytes.subarray(20, 20 + w[4])) };
}

function rig() {
  const gl = new FakeGl();
  const scratch = new FakeGl();
  const canvases = new Map([[NODE, fakeCanvas(gl)], [NODE + 1, fakeCanvas(gl)]]);
  const answers = [];
  const gpu = createGpu({
    canvasOf: (node) => canvases.get(node) ?? null,
    makeCanvas: () => fakeCanvas(scratch),
    answer: (bytes) => answers.push(readAnswer(bytes)),
  });
  return { gpu, gl, scratch, canvases, answers };
}

test("a table with textures reads back as the core writes it", () => {
  const hex = readFileSync(new URL("./fixtures/gpu-texture-table-bytes.hex", import.meta.url), "utf8").trim();
  const t = readGpuTable(Uint8Array.from(hex.match(/../g), (h) => parseInt(h, 16)));
  assert.deepEqual(t.uniforms, [{ name: "u_n", ty: GPU_TYPE.I32, size: 1, len: 1 }]);
  assert.deepEqual(t.textures, [
    { name: "u_pic", format: RGBA8, width: 8, height: 6 },
    { name: "u_other", format: RGBA8, width: 1, height: 1 },
  ]);
});

test("a texture row the core would refuse is refused: format, size, names, a zero count, trailing bytes", () => {
  const u = [["u_a", GPU_TYPE.F32, 1, 1]];
  assert.equal(readGpuTable(table(u, [["t", RGBA8, 2048, 2048]])).textures.length, 1, "the largest side holds");
  assert.throws(() => readGpuTable(table(u, [["t", 9, 2, 2]])), /texture format 9/);
  assert.throws(() => readGpuTable(table(u, [["t", RGBA8, 0, 2]])), /texture size/);
  assert.throws(() => readGpuTable(table(u, [["t", RGBA8, 2, 0]])), /texture size/);
  assert.throws(() => readGpuTable(table(u, [["t", RGBA8, 2049, 2]])), /texture size/);
  assert.throws(() => readGpuTable(table(u, [["t", RGBA8, 2, 2049]])), /texture size/);
  assert.throws(() => readGpuTable(table(u, [["u_a", RGBA8, 2, 2]])), /another row's/, "named like a uniform");
  assert.throws(() => readGpuTable(table(u, [["t", RGBA8, 2, 2], ["t", RGBA8, 1, 1]])), /another row's/, "named like a texture");
  assert.throws(() => readGpuTable(table(u, [], { count: 0 })), /zero texture count/);
  assert.throws(() => readGpuTable(table(u, [["t", RGBA8, 2, 2]], { trailing: [7] })), /after its end/);
  assert.throws(() => readGpuTable(table(u, [], { trailing: [7] })), /ends early|runs past/, "a lone word is a count with no rows");
  const many = Array.from({ length: 70 }, (_, i) => [`t${i}`, GPU_TEXTURE_FORMAT.RGBA32F, 2048, 2048]);
  assert.throws(() => readGpuTable(table([], many)), /too many words/, "the draw's one byte length covers the texels");
});

test("each texture is made once, bound to the unit of its row's order, NEAREST and clamped, and its sampler is set to that unit", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([["u_n", GPU_TYPE.I32, 1, 1]], [["u_a", RGBA8, 2, 1], ["u_b", RGBA8, 1, 2]]));
  const a = texels(2, 10), b = texels(2, 100);
  gpu.draw(1, NODE, 4, 4, draw([3], a, b));
  assert.equal(gl.named("createTexture").length, 2);
  assert.equal(gl.uploads.length, 2);
  const [ua, ub] = gl.uploads;
  assert.deepEqual([ua.unit, ub.unit], [0, 1], "the unit is the row's order");
  assert.deepEqual([ua.width, ua.height, ub.width, ub.height], [2, 1, 1, 2]);
  assert.deepEqual([...ua.bytes], a);
  assert.deepEqual([...ub.bytes], b);
  for (const up of gl.uploads) {
    assert.equal(up.internalFormat, gl.RGBA8);
    assert.equal(up.format, gl.RGBA);
    assert.equal(up.type, gl.UNSIGNED_BYTE);
    assert.equal(up.unpack.get(gl.UNPACK_ALIGNMENT), 1);
    assert.equal(up.unpack.get(gl.UNPACK_FLIP_Y_WEBGL), false, "the picture's first row is row 0");
    assert.deepEqual(gl.params.get(up.texture), {
      [gl.TEXTURE_MIN_FILTER]: gl.NEAREST,
      [gl.TEXTURE_MAG_FILTER]: gl.NEAREST,
      [gl.TEXTURE_WRAP_S]: gl.CLAMP_TO_EDGE,
      [gl.TEXTURE_WRAP_T]: gl.CLAMP_TO_EDGE,
    });
  }
  assert.notEqual(ua.texture, ub.texture);
  assert.deepEqual(gl.uniforms.get("u_a"), { method: "uniform1i", values: [0], type: "Array" });
  assert.deepEqual(gl.uniforms.get("u_b"), { method: "uniform1i", values: [1], type: "Array" });
  assert.deepEqual([...gl.uniforms.get("u_n").values], [3], "the uniforms keep their words");
  assert.equal(gl.units.get(0).id, ua.texture);
  assert.equal(gl.units.get(1).id, ub.texture);
  assert.equal(gl.named("drawArrays").length, 1);
});

test("a data texture's rows come with each draw: one program and one static texture while another grows and shrinks", () => {
  const { gpu, gl, answers } = rig();
  const UI = GPU_TEXTURE_FORMAT.RGBA32UI;
  // the table's heights are the most a draw may carry; each draw's data textures start with their own rows
  gpu.program(1, GLSL, table([["u_n", GPU_TYPE.I32, 1, 1]], [["u_grows", UI, 2, 8], ["u_still", UI, 2, 8]]));
  const block = (rows, seed) => {
    const words = [rows, ...Array.from({ length: rows * 2 * 4 }, (_, i) => seed + i)];
    return new Uint8Array(Uint32Array.from(words).buffer);
  };
  const still = block(2, 1000);
  for (const rows of [1, 4, 8, 2, 1]) gpu.draw(1, NODE, 4, 4, draw([rows], block(rows, 1), still));
  assert.equal(gl.named("drawArrays").length, 5, "every draw is drawn");
  assert.equal(gl.named("linkProgram").length, 1, "one program in the canvas's context");
  assert.equal(gl.named("createTexture").length, 2, "each row's texture is made once");
  const height = (unit) => gl.uploads.filter((u) => u.unit === unit).map((u) => u.height);
  assert.deepEqual(height(0), [1, 4, 8, 2, 1], "the growing texture takes each draw's size, shrinking too");
  assert.deepEqual(height(1), [2], "the static one is uploaded once");
  assert.equal(answers.length, 0);
});

test("a draw whose data rows are none, more than the table's, or short of their words is not drawn", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([], [["u_a", GPU_TEXTURE_FORMAT.RGBA32UI, 1, 2]]));
  const said = [];
  const error = console.error;
  console.error = (m) => said.push(m);
  try {
    for (const words of [[0], [3, ...Array(12).fill(0)], [2, 0, 0, 0, 0], [1, 0, 0, 0, 0, 0]]) {
      gpu.draw(1, NODE, 4, 4, new Uint8Array(Uint32Array.from(words).buffer));
    }
  } finally {
    console.error = error;
  }
  assert.equal(gl.named("drawArrays").length, 0);
  assert.equal(said.length, 4);
});

test("a texture is uploaded again only when its bytes or size changed, and made once", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([], [["u_a", RGBA8, 2, 1]]));
  const same = texels(2, 1);
  gpu.draw(1, NODE, 4, 4, draw([], same));
  gpu.draw(1, NODE, 4, 4, draw([], texels(2, 1)));
  assert.equal(gl.uploads.length, 1, "equal bytes are one upload");
  assert.equal(gl.named("createTexture").length, 1);
  assert.equal(gl.named("drawArrays").length, 2, "and still two draws");
  assert.deepEqual(gl.uniforms.get("u_a").values, [0], "the sampler is set each draw");
  const changed = texels(2, 1);
  changed[7] = 99;
  gpu.draw(1, NODE, 4, 4, draw([], changed));
  assert.equal(gl.uploads.length, 2, "one changed byte is an upload");
  assert.equal(gl.uploads[1].bytes[7], 99);
  assert.equal(gl.named("createTexture").length, 1, "into the same texture");
  // a size change is a new table, so a new program with its own texture
  gpu.program(2, GLSL, table([], [["u_a", RGBA8, 1, 1]]));
  gpu.draw(2, NODE, 4, 4, draw([], texels(1)));
  assert.equal(gl.uploads.length, 3);
  assert.equal(gl.named("createTexture").length, 2);
});

test("an empty picture is one zero texel", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([["u_w", GPU_TYPE.I32, 1, 1]], [["u_a", RGBA8, 1, 1]]));
  gpu.draw(1, NODE, 4, 4, draw([0], [0, 0, 0, 0]));
  assert.equal(gl.uploads.length, 1);
  assert.deepEqual([gl.uploads[0].width, gl.uploads[0].height], [1, 1]);
  assert.deepEqual([...gl.uploads[0].bytes], [0, 0, 0, 0]);
  assert.equal(gl.named("drawArrays").length, 1);
});

test("a draw whose texels are not the table's is refused whole", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([["u_n", GPU_TYPE.I32, 1, 1]], [["u_a", RGBA8, 2, 2]]));
  const saw = [];
  const was = console.error;
  console.error = (...a) => saw.push(a);
  try {
    gpu.draw(1, NODE, 4, 4, draw([1], texels(3)));
    gpu.draw(1, NODE, 4, 4, draw([1], texels(5)));
    gpu.draw(1, NODE, 4, 4, draw([1]));
  } finally {
    console.error = was;
  }
  assert.equal(saw.length, 3);
  assert.equal(gl.named("drawArrays").length, 0);
  assert.equal(gl.uploads.length, 0);
  gpu.draw(1, NODE, 4, 4, draw([1], texels(4)));
  assert.equal(gl.named("drawArrays").length, 1, "exactly the table's words and texels draw");
});

test("a texture the program does not declare is skipped, and the texture after it still reads its own texels", () => {
  // a sampler the program never reads is stripped by real drivers, so its location is null; its texels are still in the draw
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([], [["missing", RGBA8, 2, 1], ["u_b", RGBA8, 1, 1]]));
  const second = texels(1, 50);
  gpu.draw(1, NODE, 4, 4, draw([], texels(2, 7), second));
  assert.equal(gl.uploads.length, 1, "nothing is made for a sampler with no location");
  assert.deepEqual(gl.uploads[0].unit, 1, "the unit stays the row's order");
  assert.deepEqual([...gl.uploads[0].bytes], second, "the second texture's own bytes, not the skipped one's");
  assert.equal(gl.named("drawArrays").length, 1);
});

test("an unused texture in the middle or at the end leaves every other texture its own texels", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([], [["u_a", RGBA8, 1, 1], ["missing", RGBA8, 2, 2], ["u_c", RGBA8, 2, 1]]));
  const a = texels(1, 1), c = texels(2, 90);
  gpu.draw(1, NODE, 4, 4, draw([], a, texels(4, 40), c));
  assert.deepEqual(gl.uploads.map((u) => [u.unit, [...u.bytes]]), [[0, a], [2, c]]);
});

test("a table with a texture format the page cannot upload yet is a failed program, answered, and nothing is drawn", () => {
  const { gpu, gl, answers } = rig();
  gpu.program(1, GLSL, table([], [["u_a", GPU_TEXTURE_FORMAT.RGBA32F, 2, 2]]));
  assert.equal(answers.length, 1);
  assert.equal(answers[0].kind, GPU_ANSWER.COMPILE_FAILED);
  assert.equal(answers[0].tag, 1);
  assert.match(answers[0].log, /not supported yet/);
  gpu.draw(1, NODE, 4, 4, draw([], texels(4)));
  gpu.draw(1, NODE, 4, 4, draw([], texels(16)));
  assert.equal(gl.named("drawArrays").length, 0);
  assert.equal(gl.uploads.length, 0);
});

test("a name that is not UTF-8 refuses the table, as the core's decoder does", () => {
  const bad = table([["ab", GPU_TYPE.F32, 1, 1]]);
  bad.set([0xff, 0xfe], 16);
  assert.throws(() => readGpuTable(bad), /UTF-8/);
  const badTexture = table([], [["tx", RGBA8, 1, 1]]);
  // header 2 words, uniform count, texture count, then the name's length word
  badTexture.set([0xc3, 0x28], 20);
  assert.throws(() => readGpuTable(badTexture), /UTF-8/);
  assert.equal(readGpuTable(table([["é", GPU_TYPE.F32, 1, 1]])).uniforms[0].name, "é", "a valid multibyte name still reads");
});

test("a program sent again lets its textures go, in each context a canvas of it was drawn in", () => {
  const first = new FakeGl(), second = new FakeGl();
  const canvases = new Map([[NODE, fakeCanvas(first)], [NODE + 1, fakeCanvas(second)]]);
  const scratch = new FakeGl();
  const gpu = createGpu({ canvasOf: (n) => canvases.get(n) ?? null, makeCanvas: () => fakeCanvas(scratch), answer: () => {} });
  gpu.program(1, GLSL, table([], [["u_a", RGBA8, 1, 1]]));
  gpu.draw(1, NODE, 4, 4, draw([], texels(1)));
  gpu.draw(1, NODE + 1, 4, 4, draw([], texels(1, 9)));
  assert.equal(first.named("createTexture").length, 1);
  assert.equal(second.named("createTexture").length, 1, "each context makes its own");
  assert.deepEqual([...first.uploads[0].bytes], texels(1), "and holds its own canvas's bytes");
  assert.deepEqual([...second.uploads[0].bytes], texels(1, 9));
  const madeFirst = first.uploads[0].texture, madeSecond = second.uploads[0].texture;
  gpu.program(1, GLSL + "// again\n", table([], [["u_a", RGBA8, 1, 1]]));
  assert.deepEqual(first.named("deleteTexture"), [["deleteTexture", madeFirst]]);
  assert.deepEqual(second.named("deleteTexture"), [["deleteTexture", madeSecond]]);
  assert.equal(scratch.named("deleteTexture").length, 0, "the scratch context made none");
  gpu.draw(1, NODE, 4, 4, draw([], texels(1)));
  assert.equal(first.named("createTexture").length, 2, "the new program makes its own");
  assert.equal(first.uploads.length, 2);
});

test("two canvases in one context share a program's one texture, uploaded when the bytes differ", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([], [["u_a", RGBA8, 1, 1]]));
  gpu.draw(1, NODE, 4, 4, draw([], texels(1)));
  gpu.draw(1, NODE + 1, 4, 4, draw([], texels(1, 9)));
  assert.equal(gl.named("createTexture").length, 1);
  assert.equal(gl.uploads.length, 2);
});

test("a lost context forgets its textures without deleting them; a restored one makes and uploads them again", () => {
  const { gpu, gl, canvases } = rig();
  const canvas = canvases.get(NODE);
  gpu.program(1, GLSL, table([], [["u_a", RGBA8, 1, 1]]));
  gpu.draw(1, NODE, 4, 4, draw([], texels(1, 3)));
  assert.equal(gl.uploads.length, 1);
  assert.equal(canvas.fire("webglcontextlost").prevented, true);
  assert.equal(gl.named("deleteTexture").length, 0, "the browser already took them");
  canvas.fire("webglcontextrestored");
  assert.equal(gl.named("createTexture").length, 2, "made again in the restored context");
  assert.equal(gl.uploads.length, 2);
  assert.deepEqual([...gl.uploads[1].bytes], texels(1, 3), "from the last draw kept");
});

test("a read binds no picture to the unit its float target is made on, and the picture is bound again for the draw", () => {
  const { gpu, scratch, gl } = rig();
  gpu.program(1, GLSL, table([], [["u_a", RGBA8, 1, 1]]));
  gpu.draw(1, NODE, 2, 2, draw([], texels(1)));
  scratch.opts.paint = () => Array(16).fill(0.5);
  gpu.read(NODE, 4);
  const pictures = scratch.uploads.filter((u) => u.bytes);
  assert.equal(pictures.length, 1, "the read uploads the picture into its own context");
  assert.equal(pictures[0].unit, 0);
  // the target is attached and then unbound from the unit it was made on before the picture is bound there
  const calls = scratch.calls.map((c) => c[0]);
  const attach = calls.indexOf("framebufferTexture2D");
  const clear = scratch.calls.findIndex((c, i) => i > attach && c[0] === "bindTexture" && c[2] === null);
  const draws = calls.indexOf("drawArrays");
  assert.ok(attach >= 0 && clear > attach && clear < draws, "the target's unit is cleared before the draw");
  assert.equal(gl.uploads.length, 1);
});

const RGBA32UI = GPU_TEXTURE_FORMAT.RGBA32UI;
/** `n` data texels of four words each, counting up from `seed`, as the bytes a draw carries (little-endian words). */
const words = (n, seed = 0) => Array.from(new Uint8Array(Uint32Array.from({ length: n * 4 }, (_, i) => (seed + i) * 0x01010101 >>> 0).buffer));

/** A data texture's part of a draw: the word saying how many rows, then its texels. */
const rows = (n, bytes) => [...new Uint8Array(Uint32Array.of(n).buffer), ...bytes];
test("a data texture is uploaded as RGBA32UI words, NEAREST and clamped, beside RGBA8 ones, each from its own words", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([["u_n", GPU_TYPE.I32, 1, 1]], [["u_a", RGBA8, 2, 1], ["u_d", RGBA32UI, 2, 1], ["u_c", RGBA8, 1, 1]]));
  const a = texels(2, 10), d = words(2, 1), c = texels(1, 200);
  gpu.draw(1, NODE, 4, 4, draw([3], a, rows(1, d), c));
  assert.equal(gl.uploads.length, 3);
  assert.deepEqual(gl.uploads.map((u) => u.unit), [0, 1, 2], "the unit is the row's order");
  assert.deepEqual([...gl.uploads[0].bytes], a);
  assert.deepEqual([...gl.uploads[1].bytes], d, "a texel of four words, not one");
  assert.deepEqual([...gl.uploads[2].bytes], c, "the texture after it starts after its four words a texel");
  const up = gl.uploads[1];
  assert.equal(up.internalFormat, gl.RGBA32UI);
  assert.equal(up.format, gl.RGBA_INTEGER);
  assert.equal(up.type, gl.UNSIGNED_INT);
  assert.equal(up.width, 2);
  assert.deepEqual(gl.params.get(up.texture), {
    [gl.TEXTURE_MIN_FILTER]: gl.NEAREST,
    [gl.TEXTURE_MAG_FILTER]: gl.NEAREST,
    [gl.TEXTURE_WRAP_S]: gl.CLAMP_TO_EDGE,
    [gl.TEXTURE_WRAP_T]: gl.CLAMP_TO_EDGE,
  });
  assert.deepEqual(gl.uniforms.get("u_d"), { method: "uniform1i", values: [1], type: "Array" });
  assert.equal(gl.uploads[0].internalFormat, gl.RGBA8);
});

test("a data texture is uploaded again only when its words change", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([], [["u_d", RGBA32UI, 3, 1]]));
  gpu.draw(1, NODE, 4, 4, draw([], rows(1, words(3, 1))));
  gpu.draw(1, NODE, 4, 4, draw([], rows(1, words(3, 1))));
  assert.equal(gl.uploads.length, 1);
  const changed = words(3, 1);
  changed[40] = 77;
  gpu.draw(1, NODE, 4, 4, draw([], rows(1, changed)));
  assert.equal(gl.uploads.length, 2);
  assert.equal(gl.uploads[1].bytes[40], 77);
  assert.equal(gl.named("createTexture").length, 1);
});

test("a data texture the program does not declare is skipped by its four words a texel", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([], [["missing", RGBA32UI, 2, 2], ["u_b", RGBA8, 1, 1]]));
  const b = texels(1, 50);
  gpu.draw(1, NODE, 4, 4, draw([], rows(2, words(4, 9)), b));
  assert.equal(gl.uploads.length, 1);
  assert.deepEqual([...gl.uploads[0].bytes], b, "the second texture's own bytes");
});

test("a draw is held to a data texture's four words a texel", () => {
  const { gpu, gl } = rig();
  gpu.program(1, GLSL, table([], [["u_d", RGBA32UI, 2, 1]]));
  const was = console.error;
  const saw = [];
  console.error = (...a) => saw.push(a);
  try {
    gpu.draw(1, NODE, 4, 4, draw([], texels(2)));
  } finally {
    console.error = was;
  }
  assert.equal(saw.length, 1, "two RGBA8 texels are not two data texels");
  assert.equal(gl.named("drawArrays").length, 0);
  gpu.draw(1, NODE, 4, 4, draw([], rows(1, words(2))));
  assert.equal(gl.named("drawArrays").length, 1);
});
