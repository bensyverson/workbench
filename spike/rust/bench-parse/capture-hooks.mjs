// Module-customization hook for parity.mjs: records every source string the JS
// parser and lexer are called with while the kit's own tests run.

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
