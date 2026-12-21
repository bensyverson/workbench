// Draws the GPU programs the core asks for and reads them back. The core decides what a program is and what its numbers
// mean (`GPU_PROGRAM`, `GPU_DRAW`, `GPU_READ`); this file compiles the GLSL it is handed, sets uniforms by the table's
// generic rule, makes each texture row's texture from the texels the draw carries (it moves the bytes and decides nothing), draws one triangle that covers the canvas, and on a read draws the same job into a float framebuffer
// and reads the floats. It runs on the main thread beside the canvas (a WebGL context cannot be in the run worker's
// frame), and every branch here is about the browser. A failed build or read is answered, never thrown.
import { GPU_ANSWER, GPU_NAME, GPU_TEXTURE_FORMAT, GPU_TYPE, encodeGpuAnswer, readGpuTable } from "./abi.js";
import { FLOAT_EXTENSION, clearTargets, makeTargets, releaseTargets } from "./gpu-accum.js";

/** One triangle that covers the viewport, made from the vertex index: no buffers, no attributes. */
const FULL_SCREEN_VERTEX = `#version 300 es
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
`;

/** The `uniform` call's suffix for each type: `uniform{1,2,3,4}{f,i,ui}v`. */
const UNIFORM_SUFFIX = /** @type {Record<number, string>} */ ({ [GPU_TYPE.F32]: "f", [GPU_TYPE.I32]: "i", [GPU_TYPE.U32]: "ui" });

/** The view of a run of words that reads them as each type. */
const VIEW_OF = /** @type {Record<number, (buf: ArrayBuffer, at: number, n: number) => ArrayBufferView>} */ ({
  [GPU_TYPE.F32]: (buf, at, n) => new Float32Array(buf, at * 4, n),
  [GPU_TYPE.I32]: (buf, at, n) => new Int32Array(buf, at * 4, n),
  [GPU_TYPE.U32]: (buf, at, n) => new Uint32Array(buf, at * 4, n),
});

/** How many words one texel of a texture takes in a draw: one for RGBA8, four for the 16-byte formats. @param {number} format */
const wordsPerTexel = (format) => (format === GPU_TEXTURE_FORMAT.RGBA8 ? 1 : 4);

/** The most passes an accumulating surface asks for (`wb_ui::findings::MAX_PASSES`): a draw asking for more is refused. */
const MAX_PASSES = 1_000_000;

/** The most pixel-passes one `GPU_READ` of an accumulating draw is asked for (passes times pixels): a read is one job, and a page that long is a page the browser's GPU watchdog ends. */
const MAX_READ_WORK = 2 ** 32;

/** The pixel-passes between two `finish` calls of a read, so no one submission is long. */
const READ_CHUNK_WORK = 1 << 22;

/** The most passes one frame issues: a job starts at one and doubles while the GPU keeps up (a fence says whether it has). */
const MAX_PASSES_PER_FRAME = 64;

/**
 * Where a program's words lie in a draw's bytes from `from`: its uniforms' words, then each texture row's texels. A data
 * texture (`RGBA32UI`) starts with a word of its own, the rows this draw carries of it (1 to the row's height); the
 * accumulator is the page's own and takes nothing. Offsets are in bytes from `from`, `end` in bytes of `bytes`. Null when
 * the bytes do not hold them.
 * @param {{ uniforms: { size: number, len: number }[], textures: { name: string, format: number, width: number, height: number }[] }} table
 * @param {Uint8Array} bytes
 * @param {number} from
 * @returns {{ rows: { at: number, words: number, height: number }[], end: number } | null}
 */
const lay = (table, bytes, from) => {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = from + 4 * table.uniforms.reduce((n, u) => n + u.size * u.len, 0);
  const rows = [];
  for (const row of table.textures) {
    let height = row.height;
    if (row.format === GPU_TEXTURE_FORMAT.RGBA32UI) {
      if (at + 4 > bytes.length) return null;
      height = view.getUint32(at, true);
      if (!(height >= 1 && height <= row.height)) return null;
      at += 4;
    }
    const words = row.name === GPU_NAME.ACCUMULATOR ? 0 : row.width * height * wordsPerTexel(row.format);
    rows.push({ at: at - from, words, height });
    at += words * 4;
  }
  return at <= bytes.length ? { rows, end: at } : null;
};

/** What a failed build says when the browser lost the context under it: the context's doing, not the program's. */
const LOST_CONTEXT = "the browser lost the GPU context: the program may be too heavy for this GPU, or the page holds too many WebGL canvases";

/** The most pixels one read allocates floats for (16 bytes each): a read asked for more is a failed read, not an allocation. */
const MAX_READ_PIXELS = 1 << 23;

/**
 * @typedef {object} Program what the core sent for an id
 * @property {string} glsl
 * @property {{ uniforms: import("./abi.js").GpuUniform[], textures: import("./abi.js").GpuTexture[] }} table
 * @property {boolean} failed it did not build: nothing is drawn with it
 * @property {boolean} [unsaid] it cannot accumulate here, and that was answered
 */

/**
 * @typedef {object} Built a program in one context
 * @property {WebGLProgram} handle
 * @property {Map<string, WebGLUniformLocation | null>} locations
 * @property {Map<string, Texel>} textures the texture of each of the program's texture rows, made at its first draw
 */

/**
 * @typedef {object} Texel one texture in one context, and what it holds
 * @property {WebGLTexture} handle
 * @property {Uint8Array | null} held the bytes last uploaded; null before the first
 */

/**
 * @typedef {object} Draw the last draw to a node, which a read repeats
 * @property {number} program
 * @property {number} width
 * @property {number} height
 * @property {ArrayBuffer} words the uniforms' bits, in the table's order, then each texture's texels
 * @property {{ show: number, passes: number, words: ArrayBuffer } | null} accumulate an accumulating draw: the show program, the passes, and the show's words
 */

/**
 * @typedef {object} Job an accumulating surface's progress in its canvas's context
 * @property {number} node
 * @property {Draw} draw
 * @property {any} canvas
 * @property {any} gl
 * @property {import("./gpu-accum.js").Targets} targets
 * @property {number} done passes run since the last restart
 * @property {number} batch passes the next frame issues
 * @property {number} waited frames the fence has been pending
 * @property {any} fence a fence after the last frame's passes, or null
 */

/**
 * @param {object} hooks
 * @param {(node: number) => any} hooks.canvasOf the canvas the core made for a node, or null
 * @param {() => any} hooks.makeCanvas a canvas that is never shown, for checking programs and for reads
 * @param {(bytes: Uint8Array) => void} hooks.answer takes the encoded `GpuAnswer`; the page hands it to the core
 * @param {(callback: (time: number) => void) => void} [hooks.frame] calls back before the next paint (default `requestAnimationFrame`)
 */
export function createGpu(hooks) {
  /** @type {Map<number, Program>} */
  let programs = new Map();
  /** @type {Map<number, Draw>} */
  let draws = new Map();
  /** The accumulating surfaces in progress, by node. @type {Map<number, Job>} */
  let jobs = new Map();
  let framed = false;
  const nextFrame = hooks.frame ?? ((/** @type {(time: number) => void} */ f) => globalThis.requestAnimationFrame(f));
  /** The programs built in each context. @type {WeakMap<object, Map<number, Built>>} */
  let built = new WeakMap();
  /** The context of each canvas, and the one that is never shown. @type {WeakMap<object, any>} */
  const contexts = new WeakMap();
  /** The contexts of canvases a draw has gone to, so a program sent again is let go in each. @type {Set<any>} */
  const liveContexts = new Set();
  /** The contexts the browser has taken away and not given back. @type {WeakSet<object>} */
  const lost = new WeakSet();
  /** @type {any} */
  let checking;
  let checkingMade = false;

  /** @param {any} canvas @returns {any} */
  const contextOf = (canvas) => {
    if (!contexts.has(canvas)) {
      const gl = canvas.getContext("webgl2") ?? null;
      contexts.set(canvas, gl);
      if (gl && canvas.addEventListener) {
        // preventing the default is what lets the browser restore the context
        canvas.addEventListener("webglcontextlost", (/** @type {any} */ e) => { e.preventDefault(); lose(gl); });
        canvas.addEventListener("webglcontextrestored", () => restore(canvas, gl));
      }
    }
    return contexts.get(canvas);
  };

  /** The browser took `gl`: every program built in it is gone, and nothing is drawn or built in it until it is restored. @param {any} gl */
  function lose(gl) {
    lost.add(gl);
    built.delete(gl);
    for (const [node, j] of jobs) if (j.gl === gl) jobs.delete(node);
    if (gl === checking) {
      checking = undefined;
      checkingMade = false;
    }
  }

  /** The browser gave `gl` back, empty: its programs are built again as each is drawn, and each node it showed is drawn again from the last draw kept. @param {any} canvas @param {any} gl */
  function restore(canvas, gl) {
    lost.delete(gl);
    built.delete(gl);
    for (const [node, d] of draws) if (hooks.canvasOf(node) === canvas) paint(node, d);
  }

  /** Lets go of a program built in `gl` and the textures made for it. @param {any} gl @param {Built} b */
  const release = (gl, b) => {
    for (const t of b.textures.values()) gl.deleteTexture(t.handle);
    gl.deleteProgram(b.handle);
  };

  /** The context that checks programs and reads, made on the first need. */
  const scratch = () => {
    if (!checkingMade) {
      checkingMade = true;
      checking = contextOf(hooks.makeCanvas());
    }
    return checking;
  };

  /** @param {number} tag @param {number} kind @param {string} log */
  const say = (tag, kind, log) => hooks.answer(encodeGpuAnswer({ tag, kind, log }));

  /**
   * One stage, built; throws the browser's log, empty when it says nothing, when it does not compile.
   * @param {any} gl
   * @param {number} kind
   * @param {string} text
   */
  const compile = (gl, kind, text) => {
    const stage = gl.createShader(kind);
    gl.shaderSource(stage, text);
    gl.compileShader(stage);
    if (!gl.getShaderParameter(stage, gl.COMPILE_STATUS)) {
      const log = gl.getShaderInfoLog(stage) || "";
      gl.deleteShader(stage);
      throw new Error(log);
    }
    return stage;
  };

  /**
   * The program in `gl`, built the first time and kept; null, and answered once, when it does not build there. A build
   * that failed with an empty log in a context the browser has lost is retried once on a fresh canvas (`retried` marks
   * that retry, so a retry is never retried again); the retry answers its own failure.
   * @param {any} gl
   * @param {number} id
   * @param {boolean} [retried]
   * @returns {Built | null}
   */
  const build = (gl, id, retried = false) => {
    const p = programs.get(id);
    if (!p || lost.has(gl)) return null;
    let mine = built.get(gl);
    if (!mine) built.set(gl, (mine = new Map()));
    const have = mine.get(id);
    if (have) return have;
    /** @type {any} */
    let vertex = null;
    /** @type {any} */
    let fragment = null;
    /** @type {any} */
    let handle = null;
    let blank = "the program did not compile";
    try {
      vertex = compile(gl, gl.VERTEX_SHADER, FULL_SCREEN_VERTEX);
      fragment = compile(gl, gl.FRAGMENT_SHADER, p.glsl);
      blank = "the program did not link";
      handle = gl.createProgram();
      gl.attachShader(handle, vertex);
      gl.attachShader(handle, fragment);
      gl.linkProgram(handle);
      if (!gl.getProgramParameter(handle, gl.LINK_STATUS)) {
        const log = gl.getProgramInfoLog(handle) || "";
        gl.deleteProgram(handle);
        handle = null;
        throw new Error(log);
      }
    } catch (err) {
      if (vertex) gl.deleteShader(vertex);
      if (fragment) gl.deleteShader(fragment);
      const log = String(/** @type {Error} */ (err).message);
      if (!retried && !log && gl.isContextLost?.() && gl === checking) {
        // the browser lost the context under the build and its log says nothing: one retry on a fresh canvas, and the
        // program is checked in it from now on
        const retry = contextOf(hooks.makeCanvas());
        checking = retry;
        if (retry) return build(retry, id, true);
      }
      p.failed = true;
      say(id, GPU_ANSWER.COMPILE_FAILED, log || (gl.isContextLost?.() ? LOST_CONTEXT : blank));
      return null;
    }
    gl.deleteShader(vertex);
    gl.deleteShader(fragment);
    /** @type {Built} */
    const b = { handle, locations: new Map(), textures: new Map() };
    mine.set(id, b);
    return b;
  };

  /**
   * Makes the program of `id` ready to draw: kept as the core sent it, and checked at once in the context that is never
   * shown, so a program that does not build is answered now, with the browser's log, under its id. Sending an id again
   * replaces the program.
   * @param {number} id
   * @param {string} glsl
   * @param {Uint8Array} tableBytes an encoded `GpuTable`
   */
  function program(id, glsl, tableBytes) {
    for (const gl of [checking, ...liveContexts]) {
      const old = gl && built.get(gl)?.get(id);
      if (old) {
        release(gl, old);
        built.get(gl)?.delete(id);
      }
    }
    let table;
    try {
      table = readGpuTable(tableBytes);
    } catch (err) {
      programs.set(id, { glsl, table: { uniforms: [], textures: [] }, failed: true });
      say(id, GPU_ANSWER.COMPILE_FAILED, String(/** @type {Error} */ (err).message));
      return;
    }
    const unsupported = table.textures.find((t) => t.format === GPU_TEXTURE_FORMAT.RGBA32F && t.name !== GPU_NAME.ACCUMULATOR);
    if (unsupported) {
      // a float texture has no upload here: reading its texels as another format would shift every later texture
      programs.set(id, { glsl, table: { uniforms: [], textures: [] }, failed: true });
      say(id, GPU_ANSWER.COMPILE_FAILED, `the texture ${unsupported.name} has a format that is not supported yet (only RGBA8 and RGBA32UI are)`);
      return;
    }
    programs.set(id, { glsl, table, failed: false });
    for (const [node, d] of draws) {
      if (d.program === id || d.accumulate?.show === id) {
        draws.delete(node);
        dropJob(node);
      }
    }
    const gl = scratch();
    if (!gl) {
      /** @type {Program} */ (programs.get(id)).failed = true;
      say(id, GPU_ANSWER.COMPILE_FAILED, "WebGL2 is not available in this browser");
      return;
    }
    build(gl, id);
  }

  /** Whether two runs of bytes are the same bytes. @param {Uint8Array} a @param {Uint8Array} b */
  const sameBytes = (a, b) => {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
    return true;
  };

  /**
   * Sets the program's uniforms from the draw's words, in the table's order, and draws the triangle.
   * @param {any} gl
   * @param {Built} b
   * @param {Program} p
   * @param {ArrayBuffer} buf
   * @param {number} width
   * @param {number} height
   * @param {{ acc?: any, pass?: number, passes?: number }} [host] what the page itself sets: the sum so far, the pass index, the passes the sum holds
   */
  const render = (gl, b, p, buf, width, height, host = {}) => {
    gl.useProgram(b.handle);
    // the draw was held to this layout when it came
    const rows = /** @type {NonNullable<ReturnType<typeof lay>>} */ (lay(p.table, new Uint8Array(buf), 0)).rows;
    let at = 0;
    for (const u of p.table.uniforms) {
      const n = u.size * u.len;
      let loc = b.locations.get(u.name);
      if (loc === undefined) b.locations.set(u.name, (loc = gl.getUniformLocation(b.handle, u.name)));
      if (loc) gl[`uniform${u.size}${UNIFORM_SUFFIX[u.ty]}v`](loc, VIEW_OF[u.ty](buf, at, n));
      at += n;
    }
    // each texture's texels follow the uniforms' words, in the table's order; its unit is its row's order
    p.table.textures.forEach((row, unit) => {
      let loc = b.locations.get(row.name);
      if (loc === undefined) b.locations.set(row.name, (loc = gl.getUniformLocation(b.handle, row.name)));
      if (row.name === GPU_NAME.ACCUMULATOR) {
        // the sum so far is the page's own texture: no texels in the draw, bound to its row's unit
        if (loc && host.acc) {
          gl.activeTexture(gl.TEXTURE0 + unit);
          gl.bindTexture(gl.TEXTURE_2D, host.acc);
          gl.uniform1i(loc, unit);
        }
        return;
      }
      // where this draw holds the texture's words, and how many rows of them; a sampler the driver dropped changes neither
      const { at: from, words, height: tall } = rows[unit];
      const texels = new Uint8Array(buf, from, words * 4);
      const data = row.format === GPU_TEXTURE_FORMAT.RGBA32UI ? new Uint32Array(buf, from, words) : null;
      if (!loc) return;
      let t = b.textures.get(row.name);
      if (!t) b.textures.set(row.name, (t = { handle: gl.createTexture(), held: null }));
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, t.handle);
      if (!t.held || !sameBytes(t.held, texels)) {
        // no hardware filtering: the kit's own arithmetic reads texels, so every edge is `texelFetch`
        gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
        if (data) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32UI, row.width, tall, 0, gl.RGBA_INTEGER, gl.UNSIGNED_INT, data);
        else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, row.width, tall, 0, gl.RGBA, gl.UNSIGNED_BYTE, texels);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        t.held = texels.slice();
      }
      gl.uniform1i(loc, unit);
    });
    /** @type {[string, number | undefined, "uniform1i" | "uniform1f"][]} */
    const hostUniforms = [[GPU_NAME.PASS, host.pass, "uniform1i"], [GPU_NAME.PASSES, host.passes, "uniform1f"]];
    for (const [name, value, set] of hostUniforms) {
      if (value === undefined) continue;
      let loc = b.locations.get(name);
      if (loc === undefined) b.locations.set(name, (loc = gl.getUniformLocation(b.handle, name)));
      if (loc) gl[set](loc, value);
    }
    gl.viewport(0, 0, width, height);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };

  /**
   * Draws a program to the canvas of a node, at a size, with its uniforms' words (`GPU_DRAW`). The draw is kept for a read.
   * A program never sent, or one that did not build, draws nothing.
   * @param {number} id
   * @param {number} node
   * @param {number} width
   * @param {number} height
   * @param {Uint8Array} wordBytes the words, little-endian, at any offset
   */
  function draw(id, node, width, height, wordBytes) {
    sweepJobs();
    const p = programs.get(id);
    if (!p || p.failed) return;
    const mine = lay(p.table, wordBytes, 0);
    const accumulates = p.table.textures.some((t) => t.name === GPU_NAME.ACCUMULATOR);
    const refuse = (/** @type {string} */ why) => {
      console.error(why);
      draws.delete(node);
      dropJob(node);
    };
    const slice = (/** @type {number} */ from, /** @type {number} */ to) => /** @type {ArrayBuffer} */ (wordBytes.buffer.slice(wordBytes.byteOffset + from, wordBytes.byteOffset + to));
    /** @type {Draw} */
    let d;
    let need = 0;
    if (accumulates) {
      // the program's own words, then the show program's id, the passes, and the show's own words (its table says how many)
      if (!mine || wordBytes.length < mine.end + 8) return refuse(`a draw of program ${id} accumulates, and carries ${wordBytes.length} bytes: they do not hold its words and then the show's`);
      need = mine.end;
      const tail = new Uint32Array(slice(need, need + 8));
      const show = programs.get(tail[0]);
      if (!show || show.failed || !show.table.textures.some((t) => t.name === GPU_NAME.ACCUMULATOR)) return refuse(`a draw of program ${id} names ${tail[0]} to show it, and that is no program that shows an accumulation`);
      if (!(tail[1] >= 1 && tail[1] <= MAX_PASSES)) return refuse(`a draw of program ${id} asks for ${tail[1]} passes, and the page runs from 1 to ${MAX_PASSES}`);
      const theirs = lay(show.table, wordBytes, need + 8);
      if (!theirs || wordBytes.length !== theirs.end) return refuse(`a draw of program ${id} carries ${wordBytes.length} bytes, which its table and its show's do not account for`);
      d = { program: id, width, height, words: slice(0, need), accumulate: { show: tail[0], passes: tail[1], words: slice(need + 8, wordBytes.length) } };
    } else {
      // a draw built for another table (an older one, a newer one) would read its words as other uniforms
      if (!mine || wordBytes.length !== mine.end) return refuse(`a draw of program ${id} carries ${wordBytes.length} bytes of uniforms and texels, which its table does not account for`);
      d = { program: id, width, height, words: slice(0, wordBytes.length), accumulate: null };
    }
    draws.set(node, d);
    paint(node, d);
  }

  /**
   * Draws `d` to the canvas of `node`, if it has one and its context is there.
   * @param {number} node
   * @param {Draw} d
   */
  function paint(node, d) {
    const p = programs.get(d.program);
    const canvas = hooks.canvasOf(node);
    if (!p || p.failed || !canvas) return;
    const gl = contextOf(canvas);
    if (!gl || lost.has(gl)) return;
    liveContexts.add(gl);
    if (canvas.width !== d.width) canvas.width = d.width;
    if (canvas.height !== d.height) canvas.height = d.height;
    if (d.accumulate) return restart(node, d, canvas, gl);
    dropJob(node);
    const b = build(gl, d.program);
    if (b) render(gl, b, p, d.words, d.width, d.height);
  }

  /** Deletes the job's pending fence, if it has one. @param {Job} j */
  function dropFence(j) {
    if (j.fence && !lost.has(j.gl)) j.gl.deleteSync(j.fence);
    j.fence = null;
  }

  /** Lets go of a node's job, its fence and its targets. @param {number} node */
  function dropJob(node) {
    const j = jobs.get(node);
    if (!j) return;
    jobs.delete(node);
    dropFence(j);
    if (!lost.has(j.gl)) releaseTargets(j.gl, j.targets);
  }

  /** Lets go of the jobs whose canvas the page no longer shows: a finished job asks for no frame, so nothing else would see. */
  function sweepJobs() {
    for (const [node, j] of [...jobs]) if (hooks.canvasOf(node) !== j.canvas) dropJob(node);
  }

  /**
   * A new draw to an accumulating node: the sum starts over from pass 0 (the core sends a draw exactly when what the surface's
   * function reads, its passes or its show changed), in targets kept if the size is the same.
   * @param {number} node
   * @param {Draw} d
   * @param {any} canvas
   * @param {any} gl
   */
  function restart(node, d, canvas, gl) {
    let job = jobs.get(node);
    if (job && (job.gl !== gl || job.canvas !== canvas || job.targets.width !== d.width || job.targets.height !== d.height)) {
      dropJob(node);
      job = undefined;
    }
    if (!job) {
      const made = makeTargets(gl, d.width, d.height);
      if ("why" in made) {
        // said once for a program: a page that cannot accumulate would repeat it on every draw
        const p = /** @type {Program} */ (programs.get(d.program));
        if (!p.unsaid) say(d.program, GPU_ANSWER.COMPILE_FAILED, `this GPU cannot accumulate: ${made.why}`);
        p.unsaid = true;
        return;
      }
      job = { node, draw: d, canvas, gl, targets: made.targets, done: 0, batch: 1, waited: 0, fence: null };
      jobs.set(node, job);
    }
    job.draw = d;
    job.done = 0;
    job.batch = 1;
    job.waited = 0;
    dropFence(job);
    clearTargets(gl, job.targets);
    schedule();
  }

  /** Asks for a frame to advance every job, once. */
  function schedule() {
    if (framed) return;
    framed = true;
    nextFrame(() => {
      framed = false;
      for (const [node, job] of [...jobs]) {
        if (hooks.canvasOf(node) !== job.canvas || lost.has(job.gl) || !advance(job)) dropJob(node);
      }
      if ([...jobs.values()].some((j) => j.done < /** @type {NonNullable<Draw["accumulate"]>} */ (j.draw.accumulate).passes)) schedule();
    });
  }

  /**
   * One frame of a job: the passes this frame's batch allows, then the show on the sum so far. The batch is a measure of the
   * GPU's pace, made without reading any pixel: it doubles only when the last batch's fence had already signaled at the very
   * next frame, holds when it signaled a frame late, and halves (to one at least) while it is still pending after that. A frame
   * with a pending fence issues nothing, so work never queues up behind work. False when a program does not build here.
   * @param {Job} job
   * @returns {boolean}
   */
  function advance(job) {
    const { gl, draw: d, targets: t } = job;
    const acc = /** @type {NonNullable<Draw["accumulate"]>} */ (d.accumulate);
    const pass = build(gl, d.program), show = build(gl, acc.show);
    if (!pass || !show) return false;
    if (job.fence) {
      if (gl.clientWaitSync(job.fence, 0, 0) === gl.TIMEOUT_EXPIRED) {
        job.waited++;
        if (job.waited >= 2) job.batch = Math.max(1, job.batch >> 1);
        return true;
      }
      if (job.waited === 0) job.batch = Math.min(job.batch * 2, MAX_PASSES_PER_FRAME);
      job.waited = 0;
      dropFence(job);
    }
    const run = Math.min(job.batch, acc.passes - job.done);
    const p = /** @type {Program} */ (programs.get(d.program)), s = /** @type {Program} */ (programs.get(acc.show));
    for (let i = 0; i < run; i++) {
      const dst = 1 - t.cur;
      gl.bindFramebuffer(gl.FRAMEBUFFER, t.fbos[dst]);
      render(gl, pass, p, d.words, d.width, d.height, { acc: t.textures[t.cur], pass: job.done });
      t.cur = dst;
      job.done++;
    }
    if (run > 0) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      render(gl, show, s, acc.words, d.width, d.height, { acc: t.textures[t.cur], passes: job.done });
      if (gl.fenceSync) job.fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    }
    return true;
  }

  /**
   * Repeats the last draw to `node` into an `RGBA32F` framebuffer and answers its floats under `tag` (`GPU_READ`): rows from the
   * bottom, as `readPixels` gives them. A read that cannot be made is answered with why.
   * @param {number} node
   * @param {number} tag
   */
  function read(node, tag) {
    const fail = (/** @type {string} */ why) => say(tag, GPU_ANSWER.READ_FAILED, why);
    const d = draws.get(node);
    if (!d) return fail(`no draw to node ${node} to read`);
    if (!(d.width > 0 && d.height > 0 && d.width * d.height <= MAX_READ_PIXELS)) {
      return fail(`a read of ${d.width} by ${d.height} pixels is over the limit of ${MAX_READ_PIXELS} pixels`);
    }
    const p = /** @type {Program} */ (programs.get(d.program));
    const gl = scratch();
    if (!gl) return fail("WebGL2 is not available in this browser");
    if (d.accumulate) return readAccumulated(gl, d, d.accumulate, tag);
    if (!gl.getExtension(FLOAT_EXTENSION)) return fail(`${FLOAT_EXTENSION} is not available: a float color buffer cannot be drawn to`);
    const b = build(gl, d.program);
    if (!b) return fail("the program did not build");
    // a texture of the program is bound to its own unit for the draw; the target is made on unit 0 and let go of there, since a
    // draw to a texture that any unit still holds is a feedback loop the browser refuses
    gl.activeTexture(gl.TEXTURE0);
    const texture = gl.createTexture();
    const target = gl.createFramebuffer();
    try {
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, d.width, d.height, 0, gl.RGBA, gl.FLOAT, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, target);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
      if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) return fail("the float framebuffer is not complete");
      gl.bindTexture(gl.TEXTURE_2D, null);
      render(gl, b, p, d.words, d.width, d.height);
      const data = new Float32Array(d.width * d.height * 4);
      gl.readPixels(0, 0, d.width, d.height, gl.RGBA, gl.FLOAT, data);
      hooks.answer(encodeGpuAnswer({ tag, kind: GPU_ANSWER.PIXELS, width: d.width, height: d.height, data }));
    } finally {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.deleteFramebuffer(target);
      gl.deleteTexture(texture);
    }
  }

  /**
   * The definition of an accumulating draw, which is what a read of it answers: every pass in the scratch context, then the
   * show, into a float target and read. The picture on screen (a partial mean, maybe) is not what is read, and is not touched.
   * @param {any} gl
   * @param {Draw} d
   * @param {NonNullable<Draw["accumulate"]>} acc
   * @param {number} tag
   */
  function readAccumulated(gl, d, acc, tag) {
    const fail = (/** @type {string} */ why) => say(tag, GPU_ANSWER.READ_FAILED, why);
    const work = acc.passes * d.width * d.height;
    if (work > MAX_READ_WORK) return fail(`a read of ${acc.passes} passes of ${d.width} by ${d.height} pixels is ${work} pixel passes, over the limit of ${MAX_READ_WORK}: read fewer passes or a smaller grid`);
    const chunk = Math.max(1, Math.floor(READ_CHUNK_WORK / (d.width * d.height)));
    const pass = build(gl, d.program), show = build(gl, acc.show);
    if (!pass || !show) return fail("the program did not build");
    const made = makeTargets(gl, d.width, d.height);
    if ("why" in made) return fail(made.why);
    const t = made.targets;
    // the result is a third float target: the show draws into it, and the pixels are read from it
    const result = makeTargets(gl, d.width, d.height);
    if ("why" in result) {
      releaseTargets(gl, t);
      return fail(result.why);
    }
    const p = /** @type {Program} */ (programs.get(d.program)), s = /** @type {Program} */ (programs.get(acc.show));
    try {
      clearTargets(gl, t);
      for (let k = 0; k < acc.passes; k++) {
        const dst = 1 - t.cur;
        gl.bindFramebuffer(gl.FRAMEBUFFER, t.fbos[dst]);
        render(gl, pass, p, d.words, d.width, d.height, { acc: t.textures[t.cur], pass: k });
        t.cur = dst;
        if ((k + 1) % chunk === 0 || k + 1 === acc.passes) gl.finish();
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, result.targets.fbos[0]);
      render(gl, show, s, acc.words, d.width, d.height, { acc: t.textures[t.cur], passes: acc.passes });
      const data = new Float32Array(d.width * d.height * 4);
      gl.readPixels(0, 0, d.width, d.height, gl.RGBA, gl.FLOAT, data);
      hooks.answer(encodeGpuAnswer({ tag, kind: GPU_ANSWER.PIXELS, width: d.width, height: d.height, data }));
    } finally {
      releaseTargets(gl, t);
      releaseTargets(gl, result.targets);
    }
  }

  /** The core was restarted: whatever it sent is gone, and it sends its programs again. */
  function reset() {
    for (const gl of [checking, ...liveContexts]) {
      if (gl && !lost.has(gl)) for (const b of built.get(gl)?.values() ?? []) release(gl, b);
    }
    for (const node of [...jobs.keys()]) dropJob(node);
    programs = new Map();
    draws = new Map();
    built = new WeakMap();
    liveContexts.clear();
  }

  return { program, draw, read, reset };
}
