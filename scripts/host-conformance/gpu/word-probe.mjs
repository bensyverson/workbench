// XWLalG probe: do 32-bit words whose bits are a NaN (i32 -1 is 0xFFFFFFFF) survive an RGBA32F texture and an
// RGBA32UI texture through texelFetch? Usage: node word-probe.mjs [chromium|sleepy]
import { runChromium, GPU_FLAGS } from "../chromium.js";
import { runSleepy } from "../sleepy.js";

const page = String.raw`<!doctype html>
<meta charset="utf-8">
<div id="result"></div>
<script>
(() => {
  const out = {};
  const done = () => { const el = document.getElementById("result"); el.textContent = JSON.stringify(out); el.setAttribute("data-done", "ok"); };
  const VS = "#version 300 es\nvoid main() {\n  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));\n  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);\n}\n";
  try {
    const canvas = document.createElement("canvas"); canvas.width = 4; canvas.height = 1; document.body.appendChild(canvas);
    const gl = canvas.getContext("webgl2");
    gl.getExtension("EXT_color_buffer_float");
    const program = (fs) => {
      const v = gl.createShader(gl.VERTEX_SHADER); gl.shaderSource(v, VS); gl.compileShader(v);
      const f = gl.createShader(gl.FRAGMENT_SHADER); gl.shaderSource(f, fs); gl.compileShader(f);
      if (!gl.getShaderParameter(f, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(f));
      const p = gl.createProgram(); gl.attachShader(p, v); gl.attachShader(p, f); gl.linkProgram(p);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
      return p;
    };
    // 16 words: NaN patterns (i32 -1, a quiet NaN with payload, a signaling NaN), infinities, a denormal, -0, ordinary
    const words = new Uint32Array([0xFFFFFFFF, 0x7FC00001, 0x7F800001, 0xFFC12345, 0x7F800000, 0xFF800000, 0x00000001, 0x80000000,
      0x3F800000, 0xFFFFFFFE, 0x80000001, 0x7FFFFFFF, 0x00000000, 0x12345678, 0xDEADBEEF, 0xC0000000]);
    // target: an RGBA32F framebuffer; the shader writes 1.0 per component whose bits matched, else 0.0
    const target = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, target);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 4, 1, 0, gl.RGBA, gl.FLOAT, null);
    const fb = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, target, 0);
    const expected = "uniform uvec4 want[4];\n";
    const run = (internal, format, type, view, sampler, bitsOf) => {
      const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texImage2D(gl.TEXTURE_2D, 0, internal, 4, 1, 0, format, type, view);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      const p = program("#version 300 es\nprecision highp float; precision highp int; precision highp usampler2D;\nuniform " + sampler + " data; " + expected +
        "out vec4 color;\nvoid main() { int x = int(gl_FragCoord.x); uvec4 got = " + bitsOf + "(texelFetch(data, ivec2(x, 0), 0)); color = vec4(equal(got, want[x])); }\n");
      gl.useProgram(p);
      gl.uniform1i(gl.getUniformLocation(p, "data"), 1);
      gl.uniform4uiv(gl.getUniformLocation(p, "want"), words);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb); gl.viewport(0, 0, 4, 1); gl.drawArrays(gl.TRIANGLES, 0, 3);
      const d = new Float32Array(16); gl.readPixels(0, 0, 4, 1, gl.RGBA, gl.FLOAT, d);
      const bad = []; for (let i = 0; i < 16; i++) if (d[i] !== 1) bad.push("0x" + words[i].toString(16));
      return { matched: 16 - bad.length, of: 16, bad, err: gl.getError() };
    };
    out.rgba32f = run(gl.RGBA32F, gl.RGBA, gl.FLOAT, new Float32Array(words.buffer), "sampler2D", "floatBitsToUint");
    out.rgba32ui = run(gl.RGBA32UI, gl.RGBA_INTEGER, gl.UNSIGNED_INT, words, "usampler2D", "");
    done();
  } catch (e) { out.error = String((e && e.stack) || e); done(); }
})();
</script>
`;
const engine = process.argv[2] ?? "chromium";
const run = engine === "sleepy" ? await runSleepy({ html: page }, { timeoutMs: 60000 }) : await runChromium({ html: page }, { flags: GPU_FLAGS, timeoutMs: 60000 });
console.log(engine + ": " + run.text);
if (run.console?.length) console.log("console:", run.console.slice(0, 5).map((c) => `${c.level}: ${c.text}`).join(" | "));
