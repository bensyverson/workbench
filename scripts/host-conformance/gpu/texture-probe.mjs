// XWLalG probe: float render targets and accumulation, RGBA8 sampling, LINEAR filter precision and default-block
// uniform array packing, in the page's WebGL2 context (getContext("webgl2"), no attributes, as web/gpu.js contextOf),
// through the repo's headless drivers. Usage: node texture-probe.mjs [chromium|sleepy]
import { runChromium, GPU_FLAGS } from "../chromium.js";
import { runSleepy } from "../sleepy.js";

const page = String.raw`<!doctype html>
<meta charset="utf-8">
<div id="result"></div>
<script>
(() => {
  const out = {};
  const done = () => {
    const el = document.getElementById("result");
    el.textContent = JSON.stringify(out);
    el.setAttribute("data-done", "ok");
  };
  const VS = "#version 300 es\nvoid main() {\n  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));\n  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);\n}\n";
  try {
    const canvas = document.createElement("canvas");
    canvas.width = 16; canvas.height = 16;
    document.body.appendChild(canvas);
    const gl = canvas.getContext("webgl2");
    if (!gl) { out.error = "no webgl2"; return done(); }
    out.renderer = gl.getParameter(gl.RENDERER);
    out.version = gl.getParameter(gl.VERSION);
    const P = (n) => gl.getParameter(gl[n]);
    out.limits = {};
    for (const n of ["MAX_FRAGMENT_UNIFORM_VECTORS", "MAX_TEXTURE_IMAGE_UNITS", "MAX_COMBINED_TEXTURE_IMAGE_UNITS",
      "MAX_DRAW_BUFFERS", "MAX_COLOR_ATTACHMENTS", "MAX_UNIFORM_BLOCK_SIZE", "MAX_FRAGMENT_UNIFORM_BLOCKS", "MAX_TEXTURE_SIZE"]) out.limits[n] = P(n);
    out.ext = {};
    for (const e of ["EXT_color_buffer_float", "EXT_float_blend", "OES_texture_float_linear", "EXT_color_buffer_half_float"]) out.ext[e] = !!gl.getExtension(e);

    const program = (fs) => {
      const v = gl.createShader(gl.VERTEX_SHADER); gl.shaderSource(v, VS); gl.compileShader(v);
      const f = gl.createShader(gl.FRAGMENT_SHADER); gl.shaderSource(f, fs); gl.compileShader(f);
      if (!gl.getShaderParameter(f, gl.COMPILE_STATUS)) return { ok: false, log: "compile: " + gl.getShaderInfoLog(f) };
      const p = gl.createProgram(); gl.attachShader(p, v); gl.attachShader(p, f); gl.linkProgram(p);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) return { ok: false, log: "link: " + gl.getProgramInfoLog(p) };
      return { ok: true, p };
    };
    const W = 16, H = 16;
    const floatTarget = (w, h, data) => {
      const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, w, h, 0, gl.RGBA, gl.FLOAT, data || null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      const fb = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0);
      const complete = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
      return { t, fb, complete };
    };
    const readFloats = (fb, w, h) => { gl.bindFramebuffer(gl.FRAMEBUFFER, fb); const d = new Float32Array(w * h * 4); gl.readPixels(0, 0, w, h, gl.RGBA, gl.FLOAT, d); return d; };

    // 1. accumulation: per-sample values, then ping-pong and additive blend, compared with an f32 sum of the samples
    const ACC = "#version 300 es\nprecision highp float; precision highp int;\nuniform sampler2D prev; uniform int k; uniform int mode;\nout vec4 color;\n" +
      "vec4 sampleOf(ivec2 p, int k) { float s = float(k) * 0.37 + float(p.x) * 0.013 - float(p.y) * 0.29 + 1.0 / 3.0; return vec4(s, -1.5 * s, 100.0 * s + 7.0, sin(s)); }\n" +
      "void main() { ivec2 p = ivec2(gl_FragCoord.xy); vec4 s = sampleOf(p, k); color = mode == 0 ? texelFetch(prev, p, 0) + s : s; }\n";
    const acc = program(ACC);
    if (!acc.ok) { out.error = acc.log; return done(); }
    const N = 64;
    const A = floatTarget(W, H), B = floatTarget(W, H), S = floatTarget(W, H);
    out.rgba32fComplete = A.complete && B.complete && S.complete;
    gl.useProgram(acc.p);
    const kAt = gl.getUniformLocation(acc.p, "k"), modeAt = gl.getUniformLocation(acc.p, "mode"), prevAt = gl.getUniformLocation(acc.p, "prev");
    gl.uniform1i(prevAt, 0);
    gl.viewport(0, 0, W, H);
    // samples alone
    const samples = [];
    gl.uniform1i(modeAt, 1);
    // a sampler bound to the attached texture is a feedback loop even when the shader does not read it
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, A.t);
    for (let k = 0; k < N; k++) { gl.bindFramebuffer(gl.FRAMEBUFFER, S.fb); gl.uniform1i(kAt, k); gl.drawArrays(gl.TRIANGLES, 0, 3); samples.push(readFloats(S.fb, W, H)); }
    // the f32 sum of the GPU's own samples, in order
    const want = new Float32Array(W * H * 4);
    for (const s of samples) for (let i = 0; i < want.length; i++) want[i] = Math.fround(want[i] + s[i]);
    // ping-pong: clear A, then each frame reads one and writes the other
    for (const T of [A, B]) { gl.bindFramebuffer(gl.FRAMEBUFFER, T.fb); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT); }
    gl.uniform1i(modeAt, 0);
    let src = A, dst = B;
    for (let k = 0; k < N; k++) {
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, src.t);
      gl.bindFramebuffer(gl.FRAMEBUFFER, dst.fb); gl.uniform1i(kAt, k); gl.drawArrays(gl.TRIANGLES, 0, 3);
      [src, dst] = [dst, src];
    }
    gl.bindTexture(gl.TEXTURE_2D, null);
    const pp = readFloats(src.fb, W, H);
    const cmp = (got) => { let exact = 0, worst = 0; for (let i = 0; i < want.length; i++) { if (Object.is(got[i], want[i])) exact++; worst = Math.max(worst, Math.abs(got[i] - want[i])); } return { exact, of: want.length, worst }; };
    out.pingPong = cmp(pp);
    out.pingPongSample = Array.from(pp.slice(0, 4));
    out.wantSample = Array.from(want.slice(0, 4));
    out.sampleNonZero = samples[5].some((x) => x !== 0);
    // additive blend into one float target
    if (out.ext.EXT_float_blend) {
      const C = floatTarget(W, H);
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, A.t);
      gl.bindFramebuffer(gl.FRAMEBUFFER, C.fb); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); gl.blendEquation(gl.FUNC_ADD);
      gl.uniform1i(modeAt, 1);
      for (let k = 0; k < N; k++) { gl.uniform1i(kAt, k); gl.drawArrays(gl.TRIANGLES, 0, 3); }
      gl.disable(gl.BLEND);
      out.blend = cmp(readFloats(C.fb, W, H));
    }

    // 2. RGBA8 texelFetch: is a byte c read as fround(c / 255)?
    {
      const bytes = new Uint8Array(W * H * 4); for (let i = 0; i < bytes.length; i++) bytes[i] = i % 256;
      const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, t);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, W, H, 0, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      const f = program("#version 300 es\nprecision highp float;\nuniform sampler2D img; out vec4 color;\nvoid main() { color = texelFetch(img, ivec2(gl_FragCoord.xy), 0); }\n");
      gl.useProgram(f.p); gl.uniform1i(gl.getUniformLocation(f.p, "img"), 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, S.fb); gl.drawArrays(gl.TRIANGLES, 0, 3);
      const got = readFloats(S.fb, W, H);
      let exact = 0, worst = 0;
      for (let i = 0; i < got.length; i++) { const w = Math.fround(bytes[i] / 255); if (Object.is(got[i], w)) exact++; worst = Math.max(worst, Math.abs(got[i] - w)); }
      out.rgba8Fetch = { exact, of: got.length, worst };
    }

    // 3. hardware LINEAR filtering of RGBA8 between 0 and 255, against the exact lerp
    {
      const L = floatTarget(256, 1);
      const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 2, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([0, 0, 0, 0, 255, 255, 255, 255]));
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      // x from texel 0's center (u = 0.25) to texel 1's (u = 0.75) over 256 pixels in one row
      const f = program("#version 300 es\nprecision highp float;\nuniform sampler2D img; out vec4 color;\nvoid main() { float t = (gl_FragCoord.x - 0.5) / 255.0; color = vec4(texture(img, vec2(0.25 + 0.5 * t, 0.5)).r, t, 0.0, 1.0); }\n");
      gl.useProgram(f.p); gl.uniform1i(gl.getUniformLocation(f.p, "img"), 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, L.fb); gl.viewport(0, 0, 256, 1); gl.drawArrays(gl.TRIANGLES, 0, 3);
      const got = readFloats(L.fb, 256, 1);
      let worst = 0; const levels = new Set();
      for (let x = 0; x < 256; x++) { const v = got[x * 4], t = got[x * 4 + 1]; worst = Math.max(worst, Math.abs(v - t)); levels.add(v); }
      out.linearFilter = { worstVsExactLerp: worst, distinctValuesOver256Steps: levels.size };
      gl.viewport(0, 0, W, H);
    }

    // 4. default-block uniform arrays: what links, against MAX_FRAGMENT_UNIFORM_VECTORS
    {
      const M = out.limits.MAX_FRAGMENT_UNIFORM_VECTORS;
      const one = (n) => program("#version 300 es\nprecision highp float;\nuniform float a[" + n + "]; out vec4 color;\nvoid main() { color = vec4(a[int(gl_FragCoord.x) % " + n + "]); }\n");
      const two = (n) => program("#version 300 es\nprecision highp float;\nuniform float a[" + n + "]; uniform float b[" + n + "]; out vec4 color;\nvoid main() { int i = int(gl_FragCoord.x) % " + n + "; color = vec4(a[i] + b[i]); }\n");
      const four = (n) => program("#version 300 es\nprecision highp float;\nuniform float a[" + n + "]; uniform float b[" + n + "]; uniform float c[" + n + "]; uniform float d[" + n + "]; out vec4 color;\nvoid main() { int i = int(gl_FragCoord.x) % " + n + "; color = vec4(a[i], b[i], c[i], d[i]); }\n");
      const st = (n) => program("#version 300 es\nprecision highp float; precision highp int;\nstruct L { int count; float items[" + n + "]; }; uniform L s; out vec4 color;\nvoid main() { int i = int(gl_FragCoord.x) % s.count; color = vec4(s.items[i]); }\n");
      const v4 = (n) => program("#version 300 es\nprecision highp float;\nuniform vec4 a[" + n + "]; out vec4 color;\nvoid main() { color = a[int(gl_FragCoord.x) % " + n + "]; }\n");
      const res = (r) => r.ok ? "links" : r.log.slice(0, 120);
      out.packing = {
        M,
        floatArray_M: res(one(M - 2)), floatArray_Mplus: res(one(M + 8)), floatArray_2M: res(one(2 * M)), floatArray_4M: res(one(4 * M - 8)),
        twoFloatArrays_M: res(two(M - 2)), fourFloatArrays_M: res(four(M - 2)), fourFloatArrays_Mplus: res(four(M + 8)),
        structList_M: res(st(M - 4)), structList_Mplus: res(st(M + 8)),
        vec4Array_M: res(v4(M - 2)), vec4Array_Mplus: res(v4(M + 8)),
      };
    }
    out.glError = gl.getError();
    done();
  } catch (e) { out.error = String((e && e.stack) || e); done(); }
})();
</script>
`;

const engine = process.argv[2] ?? "chromium";
const run = engine === "sleepy"
  ? await runSleepy({ html: page }, { timeoutMs: 60000 })
  : await runChromium({ html: page }, { flags: GPU_FLAGS, timeoutMs: 60000 });
console.log(engine + ": " + run.text);
if (run.console?.length) console.log("console:", run.console.map((c) => `${c.level}: ${c.text}`).join(" | "));
