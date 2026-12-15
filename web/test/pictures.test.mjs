// web/pictures.js: the browser's picture codecs for a step's `Decode` and `Encode` (bench/HOST.md `[host.decode]`), here
// over a fake `createImageBitmap` and `OffscreenCanvas`: what they are asked, the size a `fit` gives, and the outcome.
import test from "node:test";
import assert from "node:assert/strict";
import { PICTURE_FORMAT, PICTURE_OUTCOME } from "../abi.js";
import { decodePicture, encodePicture, fitted } from "../pictures.js";

const dec = new TextDecoder();

/** A browser's picture globals: a bitmap of `size`, and a canvas that keeps what was done to it. */
function browser({ size = [4, 2], decodes = true, type = /** @type {string | null} */ (null) } = {}) {
  /** @type {any[]} */
  const log = [];
  class Canvas {
    /** @param {number} width @param {number} height */
    constructor(width, height) {
      this.width = width;
      this.height = height;
      log.push(["canvas", width, height]);
    }
    getContext() {
      const { width, height } = this;
      return {
        drawImage: (/** @type {any} */ _, /** @type {number[]} */ ...at) => log.push(["draw", ...at]),
        getImageData: () => ({ data: new Uint8ClampedArray(width * height * 4).fill(7) }),
        putImageData: (/** @type {any} */ image) => log.push(["put", image.width, image.height, [...image.data]]),
      };
    }
    /** @param {{ type: string, quality: number }} as */
    async convertToBlob(as) {
      log.push(["convert", as.type, as.quality]);
      return new Blob([Uint8Array.of(1, 2, 3)], { type: type ?? as.type });
    }
  }
  const env = {
    OffscreenCanvas: Canvas,
    ImageData: class {
      /** @param {Uint8ClampedArray} data @param {number} width @param {number} height */
      constructor(data, width, height) {
        this.data = data;
        this.width = width;
        this.height = height;
      }
    },
    createImageBitmap: async (/** @type {Blob} */ blob, /** @type {any} */ options) => {
      log.push(["bitmap", blob.size, options]);
      if (!decodes) throw new Error("InvalidStateError");
      return { width: size[0], height: size[1], close: () => log.push(["close"]) };
    },
  };
  return { env: /** @type {any} */ (env), log };
}

test("fit bounds the longer side and never loses a side, as headless `wb` scales", () => {
  assert.deepEqual(fitted(10, 5, 4), [4, 2]);
  assert.deepEqual(fitted(8, 32, 4), [1, 4]);
  assert.deepEqual(fitted(1000, 1, 10), [10, 1]);
  assert.deepEqual(fitted(3000, 2000, 1000), [1000, 667]);
  assert.deepEqual(fitted(2, 3, 4), [2, 3]);
  assert.deepEqual(fitted(2, 3, 0), [2, 3]);
});

test("a decode gives the pixels at the size fit asks, unpremultiplied and turned as the file says", async () => {
  const { env, log } = browser({ size: [10, 5] });
  const got = await decodePicture(Uint8Array.of(1, 2, 3), 4, env);
  assert.deepEqual([got.outcome, got.width, got.height], [PICTURE_OUTCOME.DONE, 4, 2]);
  assert.equal(got.data.length, 4 * 2 * 4);
  assert.deepEqual(log[0], ["bitmap", 3, { premultiplyAlpha: "none", imageOrientation: "from-image" }]);
  assert.deepEqual(log.filter((l) => l[0] === "draw"), [["draw", 0, 0, 4, 2]]);
  assert.deepEqual(log.at(-1), ["close"]);
});

test("a picture past the pixel limit is too large, and bytes that are no picture are failed with why", async () => {
  const huge = browser({ size: [100_000, 100_000] });
  assert.equal((await decodePicture(Uint8Array.of(1), 100, huge.env)).outcome, PICTURE_OUTCOME.TOO_LARGE);
  assert.ok(!huge.log.some((l) => l[0] === "canvas"), "no canvas is made for it");
  const bad = await decodePicture(Uint8Array.of(1), 0, browser({ decodes: false }).env);
  assert.equal(bad.outcome, PICTURE_OUTCOME.FAILED);
  assert.match(dec.decode(bad.data), /picture/);
  assert.equal((await decodePicture(Uint8Array.of(1), 0, /** @type {any} */ ({}))).outcome, PICTURE_OUTCOME.FAILED);
});

test("a picture whose answer passes one blob (128 MiB of pixels) makes no canvas, and one fit shrinks is done", async () => {
  const over = browser({ size: [8192, 4097] });
  assert.equal((await decodePicture(Uint8Array.of(1), 0, over.env)).outcome, PICTURE_OUTCOME.TOO_LARGE);
  assert.ok(!over.log.some((l) => l[0] === "canvas"), "no canvas is made for it");
  assert.deepEqual(over.log.at(-1), ["close"]);
  const shrunk = browser({ size: [8192, 4097] });
  assert.equal((await decodePicture(Uint8Array.of(1), 4, shrunk.env)).outcome, PICTURE_OUTCOME.DONE);
  // exactly one blob is let through to the canvas (this fake canvas holds no pixels worth reading)
  const at = browser({ size: [8192, 4096] });
  at.env.OffscreenCanvas.prototype.getContext = () => ({ drawImage() {}, getImageData: () => ({ data: new Uint8ClampedArray(4) }) });
  assert.equal((await decodePicture(Uint8Array.of(1), 0, at.env)).outcome, PICTURE_OUTCOME.DONE);
});

test("an encode puts the pixels on a canvas and asks for the format and the quality", async () => {
  const { env, log } = browser();
  const rgba = Uint8Array.of(1, 2, 3, 4, 5, 6, 7, 8);
  const jpeg = await encodePicture(rgba, 2, 1, PICTURE_FORMAT.JPEG, 75, env);
  assert.deepEqual([jpeg.outcome, [...jpeg.data]], [PICTURE_OUTCOME.DONE, [1, 2, 3]]);
  assert.deepEqual(log.filter((l) => l[0] === "put"), [["put", 2, 1, [1, 2, 3, 4, 5, 6, 7, 8]]]);
  assert.deepEqual(log.at(-1), ["convert", "image/jpeg", 0.75]);
  await encodePicture(rgba, 2, 1, PICTURE_FORMAT.PNG, 75, env);
  assert.deepEqual(log.at(-1), ["convert", "image/png", 0.75]);
});

test("a browser that writes another format than asked is a failure, not a file with the wrong bytes", async () => {
  const { env } = browser({ type: "image/png" });
  const got = await encodePicture(new Uint8Array(4), 1, 1, PICTURE_FORMAT.JPEG, 90, env);
  assert.equal(got.outcome, PICTURE_OUTCOME.FAILED);
});
