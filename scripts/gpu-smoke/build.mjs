// Builds the page that smoke-tests web/gpu.js in a real WebGL2: a fixture fragment program is compiled, drawn to a canvas
// and read back as floats, and the page writes the verdict into #result. The modules are joined the way `wb bundle`
// joins them (imports dropped, `export` stripped), so the page runs from file:// where module imports are refused.
//
// Usage: node scripts/gpu-smoke/build.mjs <out.html>, then see README.md for the browser command.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const web = (name) => readFileSync(fileURLToPath(new URL(`../../web/${name}`, import.meta.url)), "utf8");

/** One module as plain script: no imports, no `export`. */
const plain = (text) => text.split("\n").filter((l) => !/^import .* from ".*";$/.test(l)).map((l) => l.replace(/^export /, "")).join("\n");

const out = process.argv[2];
if (!out) {
  console.error("usage: node scripts/gpu-smoke/build.mjs <out.html>");
  process.exit(2);
}

const smoke = `
const GLSL = "#version 300 es\\nprecision highp float;\\nuniform float u_k;\\nuniform ivec2 u_n;\\nout vec4 o;\\nvoid main() {\\n  o = vec4(gl_FragCoord.xy / vec2(float(u_n.x), float(u_n.y)), u_k, 1.0);\\n}\\n";
const W = 4, H = 2, K = 0.5;

/** An encoded GpuTable: u_k as one f32, u_n as two i32. */
function table() {
  const enc = new TextEncoder();
  const parts = [];
  const word = (n) => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n, true); parts.push(b); };
  word(VERSION); word(MESSAGE_KIND.GPU_TABLE); word(2);
  for (const [name, ty, size, len] of [["u_k", GPU_TYPE.F32, 1, 1], ["u_n", GPU_TYPE.I32, 2, 1]]) {
    const b = enc.encode(name); word(b.length); parts.push(b); word(ty); word(size); word(len);
  }
  const bytes = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { bytes.set(p, at); at += p.length; }
  return bytes;
}

function readAnswer(bytes) {
  const w = new Uint32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength - (bytes.byteLength % 4)));
  if (w[3] === GPU_ANSWER.PIXELS) return { tag: w[2], width: w[4], height: w[5], data: Array.from(new Float32Array(w.buffer, 28, w[6])) };
  return { tag: w[2], kind: w[3], log: new TextDecoder().decode(bytes.subarray(20, 20 + w[4])) };
}

const result = document.getElementById("result");
try {
  const answers = [];
  const canvas = document.getElementById("shown");
  const gpu = createGpu({ canvasOf: () => canvas, makeCanvas: () => document.createElement("canvas"), answer: (b) => answers.push(readAnswer(b)) });
  gpu.program(1, GLSL, table());
  const words = new Uint32Array(3);
  new Float32Array(words.buffer)[0] = K;
  words[1] = W; words[2] = H;
  gpu.draw(1, 7, W, H, new Uint8Array(words.buffer));
  gpu.read(7, 9);
  const want = [];
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) want.push((x + 0.5) / W, (y + 0.5) / H, K, 1);
  const got = answers.find((a) => a.tag === 9);
  const close = got && got.data && got.data.length === want.length && got.data.every((v, i) => Math.abs(v - want[i]) < 1e-6);
  gpu.program(2, "#version 300 es\\nvoid main() { nope }\\n", table());
  const failed = answers.find((a) => a.tag === 2);
  result.textContent = JSON.stringify({
    verdict: close && failed && failed.log.length > 0 ? "SMOKE PASS" : "SMOKE FAIL",
    canvas: [canvas.width, canvas.height],
    got: got && got.data, want,
    compileLog: failed && failed.log,
    answers: answers.length,
  });
} catch (err) {
  result.textContent = JSON.stringify({ verdict: "SMOKE FAIL", error: String(err && err.stack || err) });
}
`;

const html = `<!doctype html>
<meta charset="utf-8">
<canvas id="shown" width="1" height="1"></canvas>
<pre id="result">running</pre>
<script>
${plain(web("abi.js"))}
${plain(web("gpu.js"))}
${smoke}
</script>
`;
writeFileSync(out, html);
console.log(out);
