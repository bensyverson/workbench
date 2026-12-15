// The browser's picture codecs for a step's `Decode` and `Encode` (bench/HOST.md `[host.decode]`). The pixels go through a
// canvas, which keeps colors premultiplied by alpha: a partly clear pixel may come back rounded. Opaque pixels are exact.
import { PICTURE_FORMAT, PICTURE_OUTCOME } from "./abi.js";
import { MAX_BLOB_BYTES } from "./files.js";

/** The most pixels a picture may have, encoded or as a decode's source (`wb_host::MOST_PIXELS`). */
const MOST_PIXELS = 1 << 26;

/**
 * @typedef {{ createImageBitmap: typeof createImageBitmap, OffscreenCanvas: typeof OffscreenCanvas, ImageData: typeof ImageData }} PictureGlobals
 * @typedef {{ outcome: number, width: number, height: number, data: Uint8Array }} PictureAnswer
 */

/**
 * The size a picture has once its longer side is at most `fit`, keeping its shape (`wb_host::fitted`); a `fit` of 0, or
 * one it is inside, keeps its size.
 * @param {number} width
 * @param {number} height
 * @param {number} fit
 * @returns {[number, number]}
 */
export function fitted(width, height, fit) {
  const long = Math.max(width, height);
  if (fit === 0 || long <= fit) return [width, height];
  const scale = (/** @type {number} */ side) => Math.max(1, Math.floor((side * fit + Math.floor(long / 2)) / long));
  return [scale(width), scale(height)];
}

/** @returns {PictureAnswer} */
const tooLarge = () => ({ outcome: PICTURE_OUTCOME.TOO_LARGE, width: 0, height: 0, data: new Uint8Array(0) });

/** @param {string} why @returns {PictureAnswer} */
const failed = (why) => ({ outcome: PICTURE_OUTCOME.FAILED, width: 0, height: 0, data: new TextEncoder().encode(why) });

/** @param {unknown} e */
const words = (e) => String((e && /** @type {Error} */ (e).message) || e);

/**
 * A 2D context of a new canvas.
 * @param {PictureGlobals} env
 * @param {number} width
 * @param {number} height
 */
function canvas(env, width, height) {
  const made = new env.OffscreenCanvas(width, height);
  const context = made.getContext("2d", { willReadFrequently: true });
  if (!context) throw new Error(`no canvas of ${width} by ${height}`);
  return { made, context };
}

/**
 * The picture in `bytes`, its longer side at most `fit`.
 * @param {Uint8Array} bytes
 * @param {number} fit
 * @param {PictureGlobals} [env]
 * @returns {Promise<PictureAnswer>}
 */
export async function decodePicture(bytes, fit, env = globalThis) {
  let bitmap;
  try {
    bitmap = await env.createImageBitmap(new Blob([/** @type {BlobPart} */ (bytes)]), { premultiplyAlpha: "none", imageOrientation: "from-image" });
  } catch (e) {
    return failed(`not a picture this browser reads: ${words(e)}`);
  }
  try {
    const [width, height] = fitted(bitmap.width, bitmap.height, fit);
    // before the canvas and the pixels are allocated; the core has already judged a PNG or JPEG by its header
    if (bitmap.width * bitmap.height > MOST_PIXELS || width * height * 4 > MAX_BLOB_BYTES) return tooLarge();
    const { context } = canvas(env, width, height);
    context.drawImage(bitmap, 0, 0, width, height);
    const { data } = context.getImageData(0, 0, width, height);
    return { outcome: PICTURE_OUTCOME.DONE, width, height, data: new Uint8Array(data.buffer, data.byteOffset, data.byteLength) };
  } catch (e) {
    return failed(`the picture could not be read: ${words(e)}`);
  } finally {
    bitmap.close();
  }
}

/**
 * The bytes of a file of the picture. A JPEG keeps no alpha: the canvas writes a clear pixel as over black.
 * @param {Uint8Array} rgba
 * @param {number} width
 * @param {number} height
 * @param {number} format a `PICTURE_FORMAT`
 * @param {number} quality 1 to 100, read for a JPEG alone
 * @param {PictureGlobals} [env]
 * @returns {Promise<PictureAnswer>}
 */
export async function encodePicture(rgba, width, height, format, quality, env = globalThis) {
  const type = format === PICTURE_FORMAT.JPEG ? "image/jpeg" : "image/png";
  try {
    const { made, context } = canvas(env, width, height);
    const pixels = new Uint8ClampedArray(rgba.length);
    pixels.set(rgba);
    context.putImageData(new env.ImageData(pixels, width, height), 0, 0);
    const blob = await made.convertToBlob({ type, quality: quality / 100 });
    // a browser answers a type it does not write with a PNG
    if (blob.type !== type) return failed(`this browser does not write ${type}`);
    return { outcome: PICTURE_OUTCOME.DONE, width, height, data: new Uint8Array(await blob.arrayBuffer()) };
  } catch (e) {
    return failed(`the picture could not be written: ${words(e)}`);
  }
}
