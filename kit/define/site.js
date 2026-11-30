// The author's place on the current stack: the innermost frame outside kit/define, so a diagnostic
// points at the builder or define call in the author's file. Works with V8's, Firefox's and WebKit's stack formats.
//
// WebKit (JavaScriptCore) runs ES proper tail calls, and a module is strict: the last call of an arrow's chain,
// `($) => g("s").k(1).k(2)`, replaces the arrow's frame, so the stack at `.k(2)` holds no frame of the author's at all
// and the innermost outside frame is the Program function's caller (leaf 4x0Ogz). `chainedSite` tells that case from
// the call before on the same Program: the stack outside kit/define is then the earlier call's with its first frame
// gone, and the call is placed `after` the earlier one, the call made on what that call returned.

/** @import { Loc } from "../parse/ast.js" */

/**
 * A builder call's place: the file and the line and column of its method name. `after` marks a call whose own frame
 * the engine dropped (a tail call): it is the call made on the result of the call at `loc`, which the text tells.
 * @typedef {{ file: string, loc: Loc, after?: true }} CallSite
 */

const HERE = new URL(".", import.meta.url).href;
// a data: URL keeps ( and ) unescaped (encodeURIComponent leaves them), and never a raw ":<n>:<n>" (it escapes ":").
// A blob: URL is kept whole: a host compares a site's file with the URL it made
const FRAME = /((?:blob|file|https?):[^\s()]+?|data:\S+?):(\d+):(\d+)/g;
const NOWHERE = { file: "", loc: { start: { line: 1, column: 0 }, end: { line: 1, column: 0 } } };

/** Whether a frame's URL is kit/define's own (this folder, not its subfolders) or the engine's. @param {string} url */
const isKit = (url) => (url.startsWith(HERE) && !url.slice(HERE.length).includes("/")) || url.startsWith("node:");

/** The current stack's frames outside kit/define, innermost first, as `url:line:column`. */
function outsideFrames() {
  const limit = Error.stackTraceLimit;
  Error.stackTraceLimit = 100;
  const stack = new Error().stack ?? "";
  Error.stackTraceLimit = limit;
  return [...stack.matchAll(FRAME)].filter((m) => !isKit(m[1])).map((m) => ({ url: m[1], line: Number(m[2]), column: Number(m[3]) - 1 }));
}

/** @param {{ url: string, line: number, column: number } | undefined} f @returns {CallSite} */
const placeOf = (f) => (f ? { file: f.url, loc: { start: { line: f.line, column: f.column }, end: { line: f.line, column: f.column } } } : NOWHERE);

/**
 * @returns {{ file: string, loc: Loc }}
 */
export function callSite() {
  return placeOf(outsideFrames()[0]);
}

/**
 * A builder call's site, told from the call before it on the same Program (null for its first): `trail` is this
 * call's frames outside kit/define, for the next call to compare with. A trail that is the earlier one's without its
 * first frame is a call made in tail position from the frame that made the earlier call: it is placed `after` that
 * call. An earlier call that was itself placed `after` gives nothing to place by, so the stack's place stands.
 * @param {{ site: CallSite, trail: string[] } | null} before
 * @returns {{ site: CallSite, trail: string[] }}
 */
export function chainedSite(before) {
  const frames = outsideFrames();
  const trail = frames.map((f) => `${f.url}:${f.line}:${f.column}`);
  const tail = before !== null && !before.site.after && before.trail.length === trail.length + 1 && trail.every((f, i) => f === before.trail[i + 1]);
  return { site: tail ? { file: before.site.file, loc: before.site.loc, after: true } : placeOf(frames[0]), trail };
}

/**
 * Where an error was thrown, as its own stack tells it: its first frame outside kit/define, which for an error a
 * Program file's code throws is in that file. Null for a value with no stack, or a stack with no such frame.
 * @param {unknown} error
 * @returns {{ file: string, loc: Loc } | null}
 */
export function errorSite(error) {
  const stack = error !== null && typeof error === "object" && typeof (/** @type {{ stack?: unknown }} */ (error)).stack === "string" ? String(/** @type {{ stack?: unknown }} */ (error).stack) : "";
  const m = [...stack.matchAll(FRAME)].find((x) => !isKit(x[1]));
  return m ? placeOf({ url: m[1], line: Number(m[2]), column: Number(m[3]) - 1 }) : null;
}
