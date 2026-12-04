// Module-customization hook for bench-capture.mjs: wraps kit/bench's `parseBench` and `lex`
// so each source string they are given is recorded while the kit's own tests run.
// The hook edits the loaded source text only; kit/bench on disk is untouched.

export async function load(url, context, nextLoad) {
  const r = await nextLoad(url, context);
  if (url.endsWith("/kit/bench/parser.js")) {
    const source = String(r.source).replace(
      "export function parseBench(src) {",
      "export function parseBench(src) { if (globalThis.__record) (globalThis.__inputs ??= new Set()).add(src);",
    );
    return { ...r, source };
  }
  if (url.endsWith("/kit/bench/lexer.js")) {
    const source = String(r.source).replace(
      "export function lex(src, opts = {}) {",
      "export function lex(src, opts = {}) { if (globalThis.__record && opts.start === undefined) (globalThis.__inputs ??= new Set()).add(src);",
    );
    return { ...r, source };
  }
  return r;
}
