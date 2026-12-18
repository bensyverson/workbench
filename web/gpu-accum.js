// The targets of an accumulating surface's job (VIEWS.md `[gpu.accumulate]`): two RGBA32F textures the page ping-pongs, a
// pass reading the one the last pass wrote and writing the other. The core decides what a pass is and how many there are; this
// file only makes and clears the targets. It reads nothing back (a read is `gpu.js`'s, when a caller asks).

/** The float extension a float color buffer needs. */
export const FLOAT_EXTENSION = "EXT_color_buffer_float";

/**
 * @typedef {object} Targets
 * @property {any[]} textures the two RGBA32F textures
 * @property {any[]} fbos a framebuffer for each, drawing into its texture
 * @property {number} cur the index of the texture that holds the sum so far
 * @property {number} width
 * @property {number} height
 */

/**
 * Two float targets of `width` by `height` in `gl`, or why they cannot be (an empty string is no reason: they can).
 * @param {any} gl
 * @param {number} width
 * @param {number} height
 * @returns {{ targets: Targets } | { why: string }}
 */
export function makeTargets(gl, width, height) {
  if (!gl.getExtension(FLOAT_EXTENSION)) return { why: `${FLOAT_EXTENSION} is not available, so a float color buffer cannot be drawn to` };
  /** @type {Targets} */
  const targets = { textures: [], fbos: [], cur: 0, width, height };
  for (let i = 0; i < 2; i++) {
    const texture = gl.createTexture();
    const fbo = gl.createFramebuffer();
    targets.textures.push(texture);
    targets.fbos.push(fbo);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, width, height, 0, gl.RGBA, gl.FLOAT, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    const complete = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    // no unit may hold a texture that is about to be drawn to: a draw to one that any unit holds is refused
    gl.bindTexture(gl.TEXTURE_2D, null);
    if (!complete) {
      releaseTargets(gl, targets);
      return { why: "the float framebuffer is not complete" };
    }
  }
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  return { targets };
}

/** Starts the sum over: the texture the first pass reads is zero. @param {any} gl @param {Targets} t */
export function clearTargets(gl, t) {
  t.cur = 0;
  gl.bindFramebuffer(gl.FRAMEBUFFER, t.fbos[0]);
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT);
}

/** Lets go of the targets. @param {any} gl @param {Targets} t */
export function releaseTargets(gl, t) {
  for (const f of t.fbos) gl.deleteFramebuffer(f);
  for (const x of t.textures) gl.deleteTexture(x);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
}
