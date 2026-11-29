// SPIKE (leaf wPQDbH, 2026-11-29): two stack tricks the one-file form needs, because the kit reads a call's place from
// the stack and offers no other way to give one. V8 only (Error.prepareStackTrace): Node and Chrome. Not kept code.
//
// kit/define's site.js takes the innermost frame outside kit/define as the author's; a wrapper around a generated
// builder is that frame, so every site would be the wrapper's line (kit/define/handles.js says the same of itself).
// `unseen` hides this folder's wrapper frames for the length of one call. kit/compose's site.js reads its call's
// place the same way, and elaborate.js makes kit/compose's calls long after the author's: `placedAt` hands it the
// author's place as the one frame of the stack.

/** The module URLs whose frames `unseen` hides. @type {Set<string>} */
const HIDDEN = new Set([import.meta.url]);
/** @param {string} url */
export const hide = (url) => { HIDDEN.add(url); };

/** @template R @param {(error: Error, frames: any[]) => string} format @param {() => R} fn @returns {R} */
function withStack(format, fn) {
  const before = Error.prepareStackTrace;
  Error.prepareStackTrace = format;
  try { return fn(); } finally { Error.prepareStackTrace = before; }
}

/** Runs `fn` with the hidden modules' frames left out of every stack read inside it. @template R @param {() => R} fn @returns {R} */
export const unseen = (fn) => withStack((e, frames) => `${e}\n${frames.filter((f) => !HIDDEN.has(f.getFileName())).map((f) => `    at ${f}`).join("\n")}`, fn);

/** Runs `fn` with every stack read inside it holding one frame, at `site`. @template R @param {{ file: string, loc: any } | null} site @param {() => R} fn @returns {R} */
export const placedAt = (site, fn) => (site ? withStack((e) => `${e}\n    at ${site.file}:${site.loc.start.line}:${site.loc.start.column + 1}`, fn) : fn());
