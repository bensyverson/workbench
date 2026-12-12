// The text page: the page's real web/measure.js (createMeasure over a real 2D canvas) answering one MEASURE request that holds
// every string of the corpus, the way the core asks (crates/wb-abi's MeasureJob), read back as the core reads the answer
// (Float32 widths after the header). It also names the face the canvas resolved, since that differs per machine.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pageHtml, ROOT } from "../page.js";

/** The families of the panel face's stack, probed in order for the first one this machine has. */
const SENTINELS = ["serif", "sans-serif"];

/**
 * The page's face, read from the core's own constant (`PANEL_FACE`, a CSS `font` shorthand) so no copy of it can drift, and
 * the size the bound assumes (`wb_panel::SIZE`), which the face must carry.
 * @param {string} [root]
 * @returns {{ face: string, size: number }}
 */
export function panelFace(root = ROOT) {
  const ui = readFileSync(join(root, "crates/wb-ui/src/measure.rs"), "utf8");
  const panel = readFileSync(join(root, "crates/wb-panel/src/measure.rs"), "utf8");
  const face = /pub const PANEL_FACE: &str = "([^"]+)";/.exec(ui)?.[1];
  const size = /pub const SIZE: f64 = ([\d.]+);/.exec(panel)?.[1];
  if (!face || !size) throw new Error("panelFace: PANEL_FACE (crates/wb-ui/src/measure.rs) or SIZE (crates/wb-panel/src/measure.rs) not found");
  if (!face.includes(`${Number(size)}px`)) throw new Error(`panelFace: the face ${JSON.stringify(face)} is not at the bound's size, ${size}px`);
  return { face, size: Number(size) };
}

/**
 * The page for `texts` in `face`. Its answer is JSON: `{ ua, face, canvasFont, resolved, advances, widths }`, `widths` in the
 * order of `texts`.
 * @param {readonly string[]} texts
 * @param {string} face a CSS `font` shorthand
 * @returns {string}
 */
export function textPage(texts, face) {
  const script = `
const texts = ${JSON.stringify(texts)};
const face = ${JSON.stringify(face)};
const enc = new TextEncoder();
const faceBytes = enc.encode(face);
const bodies = texts.map((t) => enc.encode(t));
const head = (MEASURE_WORDS.WORDS + 2 * texts.length) * 4;
const total = head + bodies.reduce((n, b) => n + faceBytes.length + b.length, 0);
const buf = new ArrayBuffer(total);
const words = new Uint32Array(buf, 0, MEASURE_WORDS.WORDS + 2 * texts.length);
words[MEASURE_WORDS.VERSION] = VERSION;
words[MEASURE_WORDS.KIND] = MEASURE_KIND.ASK;
words[MEASURE_WORDS.JOB] = 1;
words[MEASURE_WORDS.COUNT] = texts.length;
const bytes = new Uint8Array(buf);
let at = head;
bodies.forEach((b, i) => {
  words[MEASURE_WORDS.WORDS + 2 * i] = faceBytes.length;
  words[MEASURE_WORDS.WORDS + 2 * i + 1] = b.length;
  bytes.set(faceBytes, at); at += faceBytes.length;
  bytes.set(b, at); at += b.length;
});
let canvas = null;
const measure = createMeasure(() => (canvas = document.createElement("canvas").getContext("2d")));
const answer = measure.answer(bytes);
const widths = Array.from(new Float32Array(answer.buffer, answer.byteOffset + MEASURE_WORDS.WORDS * 4, texts.length));

// What the stack resolved to: the first family whose "iMW0" differs from both sentinel faces' (an absent family falls back).
const size = /(\\d+(?:\\.\\d+)?)px/.exec(face)[1];
const probe = (/** @type {string} */ font) => { canvas.font = font; return canvas.measureText("iMW0 .").width; };
const sentinels = ${JSON.stringify(SENTINELS)}.map((s) => probe(size + "px " + s));
const families = face.replace(/^.*?\\d+(?:\\.\\d+)?px\\s*/, "").split(",").map((f) => f.trim());
const resolved = families.find((f) => f !== "monospace" && sentinels.every((s, i) => probe(size + "px " + f + ", " + ${JSON.stringify(SENTINELS)}[i]) !== s)) ?? "monospace (generic)";
canvas.font = face;
const advance = (/** @type {string} */ c) => canvas.measureText(c.repeat(20)).width / 20;
done(JSON.stringify({
  ua: navigator.userAgent, face, canvasFont: canvas.font, resolved,
  advances: { M: advance("M"), W: advance("W"), i: advance("i"), l: advance("l"), zero: advance("0"), CJK: advance("\\u65e5"), emoji: advance("\\u{1f600}") },
  widths,
}));
`;
  return pageHtml({ modules: ["abi.js", "measure.js"], script });
}
