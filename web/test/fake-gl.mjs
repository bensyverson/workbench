// A recording stand-in for a WebGL2 rendering context, with only what web/gpu.js touches. It keeps every call in order, so
// a test reads what the page asked of the browser; what a program computes is a function the test hands in (`paint`),
// since nothing here compiles GLSL. Not a browser.

let ids = 0;

export class FakeGl {
  /**
   * @param {object} [opts]
   * @param {Record<string, string>} [opts.compileLogs] a log by the stage that fails to compile (`fragment`)
   * @param {string} [opts.linkLog] makes every link fail with this log
   * @param {boolean} [opts.lost] the browser took the context: every build fails, its log empty unless another option says otherwise, and `isContextLost` says so
   * @param {boolean} [opts.floatBuffers] whether `EXT_color_buffer_float` is there (default true)
   * @param {number} [opts.framebufferStatus] what `checkFramebufferStatus` answers (default complete)
   * @param {(w: number, h: number, uniforms: Map<string, any>) => number[]} [opts.paint] the RGBA floats a draw makes, row by row from the bottom
   */
  constructor(opts = {}) {
    this.opts = opts;
    this.calls = [];
    this.uniforms = new Map();
    this.bound = null;
    this.last = null;
    this.VERTEX_SHADER = 0x8b31;
    this.FRAGMENT_SHADER = 0x8b30;
    this.COMPILE_STATUS = 0x8b81;
    this.LINK_STATUS = 0x8b82;
    this.TRIANGLES = 4;
    this.RGBA = 0x1908;
    this.RGBA32F = 0x8814;
    this.FLOAT = 0x1406;
    this.TEXTURE_2D = 0x0de1;
    this.FRAMEBUFFER = 0x8d40;
    this.COLOR_ATTACHMENT0 = 0x8ce0;
    this.FRAMEBUFFER_COMPLETE = 0x8cd5;
    this.TEXTURE_MIN_FILTER = 0x2801;
    this.TEXTURE_MAG_FILTER = 0x2800;
    this.NEAREST = 0x2600;
    this.TEXTURE0 = 0x84c0;
    this.COLOR_BUFFER_BIT = 0x4000;
    this.SYNC_GPU_COMMANDS_COMPLETE = 0x9117;
    this.ALREADY_SIGNALED = 0x911a;
    this.TIMEOUT_EXPIRED = 0x911b;
    this.fences = [];
    /** How many polls a new fence stays pending for (set it between frames to change the GPU's pace). */
    this.fenceLag = 0;
    this.TEXTURE_WRAP_S = 0x2802;
    this.TEXTURE_WRAP_T = 0x2803;
    this.CLAMP_TO_EDGE = 0x812f;
    this.RGBA8 = 0x8058;
    this.RGBA32UI = 0x8d70;
    this.RGBA_INTEGER = 0x8d99;
    this.UNSIGNED_INT = 0x1405;
    this.UNSIGNED_BYTE = 0x1401;
    this.UNPACK_ALIGNMENT = 0x0cf5;
    this.UNPACK_FLIP_Y_WEBGL = 0x9240;
    /** The active texture unit, and the texture bound to each unit. */
    this.unit = 0;
    this.units = new Map();
    /** Every texture upload: the texture, the unit it was bound to, its size, a copy of its bytes and the unpack state in force. */
    this.uploads = [];
    this.pixelStore = new Map();
    /** Every draw, in order: the texture it went into (or `"canvas"`), the units' textures and the uniforms. */
    this.draws = [];
    this.fb = null;
    /** Each texture's last `texParameteri`, by id. */
    this.params = new Map();
  }

  /** The calls named `name`, in order. */
  named(name) { return this.calls.filter((c) => c[0] === name); }

  rec(name, ...args) { this.calls.push([name, ...args]); }

  getExtension(name) {
    this.rec("getExtension", name);
    return name === "EXT_color_buffer_float" && this.opts.floatBuffers === false ? null : {};
  }

  createShader(kind) { const s = { id: ++ids, kind }; this.rec("createShader", kind); return s; }
  shaderSource(s, text) { s.text = text; this.rec("shaderSource", s.kind, text); }
  compileShader(s) { this.rec("compileShader", s.kind); }
  /** A lost context fails every build with an empty log, as the browser does; `lost` is that context. */
  isContextLost() { return this.opts.lost === true; }

  getShaderParameter(s, what) {
    this.rec("getShaderParameter", s.kind, what);
    if (this.opts.lost) return false;
    const log = this.opts.compileLogs?.[s.kind === this.FRAGMENT_SHADER ? "fragment" : "vertex"];
    return log === undefined;
  }
  getShaderInfoLog(s) {
    const log = this.opts.compileLogs?.[s.kind === this.FRAGMENT_SHADER ? "fragment" : "vertex"];
    // the WebGL spec: a lost context answers null, not an empty string
    return log ?? (this.opts.lost ? null : "");
  }
  deleteShader(s) { this.rec("deleteShader", s.kind); }
  createProgram() { const p = { id: ++ids }; this.rec("createProgram"); return p; }
  attachShader(p, s) { this.rec("attachShader", s.kind); }
  linkProgram() { this.rec("linkProgram"); }
  getProgramParameter(_p, what) { this.rec("getProgramParameter", what); return this.opts.lost ? false : this.opts.linkLog === undefined; }
  getProgramInfoLog() { return this.opts.linkLog ?? (this.opts.lost ? null : ""); }
  deleteProgram() { this.rec("deleteProgram"); }
  getUniformLocation(p, name) { this.rec("getUniformLocation", name); return name === "missing" ? null : { name }; }
  // a program keeps its own uniforms, as a real one does
  useProgram(p) { this.bound = p; this.uniforms = p.uniforms ??= new Map(); this.rec("useProgram"); }

  // `uniform1fv` ... `uniform4uiv`: recorded with a copy of the values and the type they were given as
  uniform1fv(l, v) { this.setUniform("uniform1fv", l, v); }
  uniform2fv(l, v) { this.setUniform("uniform2fv", l, v); }
  uniform3fv(l, v) { this.setUniform("uniform3fv", l, v); }
  uniform4fv(l, v) { this.setUniform("uniform4fv", l, v); }
  uniform1iv(l, v) { this.setUniform("uniform1iv", l, v); }
  uniform2iv(l, v) { this.setUniform("uniform2iv", l, v); }
  uniform3iv(l, v) { this.setUniform("uniform3iv", l, v); }
  uniform4iv(l, v) { this.setUniform("uniform4iv", l, v); }
  uniform1uiv(l, v) { this.setUniform("uniform1uiv", l, v); }
  uniform2uiv(l, v) { this.setUniform("uniform2uiv", l, v); }
  uniform3uiv(l, v) { this.setUniform("uniform3uiv", l, v); }
  uniform4uiv(l, v) { this.setUniform("uniform4uiv", l, v); }
  uniform1i(l, v) { this.setUniform("uniform1i", l, [v]); }
  uniform1f(l, v) { this.setUniform("uniform1f", l, [v]); }
  setUniform(method, loc, values) {
    const copy = values.slice();
    this.uniforms.set(loc.name, { method, values: copy, type: copy.constructor.name });
    this.rec(method, loc.name, [...copy]);
  }

  // fences: signaled once `fenceLag` polls have passed (read when the fence is made), the polls being a frame's start each
  fenceSync() { this.rec("fenceSync"); const f = { id: ++ids, polls: 0, lag: this.fenceLag ?? 0, deleted: false }; this.fences.push(f); return f; }
  clientWaitSync(f) { this.rec("clientWaitSync"); return f.polls++ >= f.lag ? this.ALREADY_SIGNALED : this.TIMEOUT_EXPIRED; }
  deleteSync(f) { this.rec("deleteSync"); f.deleted = true; }
  finish() { this.rec("finish"); }

  viewport(...a) { this.rec("viewport", ...a); this.size = [a[2], a[3]]; }
  drawArrays(...a) {
    this.rec("drawArrays", ...a);
    this.last = { size: this.size, uniforms: new Map(this.uniforms), target: this.target ?? "canvas" };
    // the whole state of one draw: where it went (the texture of the bound framebuffer, or the canvas), and which texture
    // each unit held (a texture a draw both reads and writes is the feedback loop a browser refuses)
    this.draws.push({
      into: this.target === "fbo" ? (this.fb?.tex ?? null) : "canvas",
      units: new Map(this.units),
      uniforms: new Map(this.uniforms),
      program: this.bound,
    });
  }

  createTexture() { this.rec("createTexture"); return { id: ++ids }; }
  activeTexture(u) { this.rec("activeTexture", u); this.unit = u - this.TEXTURE0; }
  bindTexture(_target, t) { this.rec("bindTexture", this.unit, t?.id ?? null); this.units.set(this.unit, t ?? null); }
  pixelStorei(name, v) { this.rec("pixelStorei", name, v); this.pixelStore.set(name, v); }
  texImage2D(...a) {
    this.rec("texImage2D", ...a);
    const bytes = a[a.length - 1];
    this.uploads.push({
      texture: this.units.get(this.unit)?.id ?? null,
      unit: this.unit,
      internalFormat: a[2],
      width: a[3],
      height: a[4],
      format: a[6],
      type: a[7],
      bytes: bytes ? new Uint8Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength)) : null,
      unpack: new Map(this.pixelStore),
    });
  }
  texParameteri(_target, name, v) {
    this.rec("texParameteri", name, v);
    const t = this.units.get(this.unit);
    if (t) this.params.set(t.id, { ...this.params.get(t.id), [name]: v });
  }
  createFramebuffer() { this.rec("createFramebuffer"); return { id: ++ids, tex: null }; }
  bindFramebuffer(_t, fb) { this.rec("bindFramebuffer", fb === null ? null : "fbo"); this.fb = fb; this.target = fb === null ? "canvas" : "fbo"; }
  framebufferTexture2D(_target, _attachment, _texTarget, tex) { this.rec("framebufferTexture2D", tex?.id ?? null); if (this.fb) this.fb.tex = tex?.id ?? null; }
  clearColor(...a) { this.rec("clearColor", ...a); }
  clear(bits) { this.rec("clear", bits, this.fb?.tex ?? null); }
  checkFramebufferStatus() { this.rec("checkFramebufferStatus"); return this.opts.framebufferStatus ?? this.FRAMEBUFFER_COMPLETE; }
  deleteTexture(t) { this.rec("deleteTexture", t?.id ?? null); }
  deleteFramebuffer() { this.rec("deleteFramebuffer"); }
  readPixels(x, y, w, h, format, type, out) {
    this.rec("readPixels", x, y, w, h, format, type);
    const values = this.opts.paint ? this.opts.paint(w, h, this.last?.uniforms ?? new Map()) : [];
    out.set(values.slice(0, out.length));
  }
}

/** A canvas that hands its context out once and keeps it, as a browser does. */
export function fakeCanvas(gl = new FakeGl(), { refuse = false } = {}) {
  const canvas = {
    width: 300,
    height: 150,
    asked: [],
    listeners: new Map(),
    addEventListener(type, fn) { canvas.listeners.set(type, fn); },
    /** What a browser does when a context is lost or comes back: the listener is called with a cancelable event. */
    fire(type) {
      const event = { type, prevented: false, preventDefault() { event.prevented = true; } };
      canvas.listeners.get(type)?.(event);
      return event;
    },
    getContext(kind, attrs) {
      canvas.asked.push([kind, attrs]);
      return refuse || kind !== "webgl2" ? null : gl;
    },
  };
  return canvas;
}
