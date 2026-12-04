// A leg's bench/ folder read as one namespace of Bench units (top-level helpers and constants), each remembering its
// file, so a diagnostic about it is reported at the leg's own line. The leg's text is only parsed, never run.
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, posix, relative, sep } from "node:path";
import { parseModule } from "../../../kit/parse/module.js";
import { functionAsArrow, functionArrowParts, topLevelRefs } from "../../../kit/parse/toplevel.js";

/**
 * @typedef {object} Unit
 * @property {string} name
 * @property {"fn" | "const"} kind
 * @property {string} src  what lowering is given: an arrow, or a constant's initializer
 * @property {string} file  relative to the leg's folder
 * @property {string} text  the file's text
 * @property {number} start  where the unit's own text starts in the file
 * @property {{ open: number, close: number, bodyStart: number }} [arrow]  for a function declaration: where `src` takes its parts from
 */
/** @typedef {{ code: string, message: string, file?: string, line?: number }} Problem */

/** @param {string} text @param {number} offset @returns {{ line: number, column: number }} */
export function lineAt(text, offset) {
  const before = text.slice(0, offset).split("\n");
  return { line: before.length, column: before[before.length - 1].length + 1 };
}

/** The offset of a (line from 1, column from 0) in `text`. @param {string} text @param {number} line @param {number} column */
function offsetOf(text, line, column) {
  let at = 0;
  for (let l = 1; l < line; l++) at = text.indexOf("\n", at) + 1;
  return at + column;
}

/**
 * Where an offset in a unit's `src` is in the leg's file.
 * @param {Unit} unit @param {number} offset
 */
export function placeOf(unit, offset) {
  let own = offset;
  if (unit.arrow) {
    const head = unit.arrow.close - unit.arrow.open + 1;
    own = offset < head ? unit.arrow.open + offset : unit.arrow.bodyStart + Math.max(0, offset - head - " => ".length);
  }
  return { file: unit.file, ...lineAt(unit.text, unit.start + own) };
}

/**
 * Where a diagnostic of a unit is. A constant is lowered as `() => (<init>)`, so its first line is shifted by that.
 * @param {Unit} unit @param {{ loc: { start: { line: number, column: number } } }} d
 */
export function placeOfDiagnostic(unit, d) {
  const { line, column } = d.loc.start;
  const shift = unit.kind === "const" && line === 1 ? "() => (".length : 0;
  return placeOf(unit, offsetOf(unit.src, line, Math.max(0, column - shift)));
}

/** @param {string} dir @returns {string[]} */
function jsFiles(dir) {
  return readdirSync(dir).sort().flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? jsFiles(p) : n.endsWith(".js") ? [p] : [];
  });
}

/**
 * @param {string} dir  the leg's folder
 * @returns {{ units: Unit[], problems: Problem[] }}  units in import order (a file after the files it imports)
 */
export function readBench(dir) {
  /** @type {Problem[]} */
  const problems = [];
  const bench = join(dir, "bench");
  const paths = existsSync(bench) ? jsFiles(bench) : [];
  if (!paths.length) return { units: [], problems: [{ code: "BP100", message: "write your Bench in bench/<file>.js" }] };
  const files = paths.map((p) => {
    const file = relative(dir, p).split(sep).join("/");
    const text = readFileSync(p, "utf8");
    /** @type {Unit[]} */
    const units = [];
    /** @type {Array<{ from: string, names: string[], line: number }>} */
    const imports = [];
    const bad = (/** @type {string} */ code, /** @type {number} */ at, /** @type {string} */ message) => problems.push({ code, file, line: lineAt(text, at).line, message });
    /** @type {any} */
    let tree;
    try { tree = parseModule(text); } catch (e) {
      const err = /** @type {Error & { loc?: { line: number } }} */ (e);
      problems.push({ code: "BP101", file, line: err.loc?.line ?? 1, message: err.message });
      return { file, units, imports };
    }
    for (const statement of tree.body) {
      if (statement.type === "ImportDeclaration") {
        const from = String(statement.source.value);
        if (!/^\.\.?\//.test(from)) { bad("BP102", statement.start, `'${from}' cannot be imported: only your own files in bench/`); continue; }
        if (statement.specifiers.some((/** @type {any} */ s) => s.type !== "ImportSpecifier" || s.imported.name !== s.local.name)) bad("BP105", statement.start, "import names as they are: import { <name> } from \"./<file>.js\"");
        imports.push({ from: posix.join(posix.dirname(file), from), names: statement.specifiers.map((/** @type {any} */ s) => s.local.name), line: lineAt(text, statement.start).line });
        continue;
      }
      const d = statement.type === "ExportNamedDeclaration" ? statement.declaration : statement;
      if (d === null && statement.source === null) continue; // `export { <name> }`
      if (d?.type === "FunctionDeclaration") {
        const own = text.slice(d.start, d.end);
        const twin = functionAsArrow(own);
        if ("error" in twin) { bad("BP103", d.start, twin.error); continue; }
        units.push({ name: d.id.name, kind: "fn", src: twin.arrow, file, text, start: d.start, arrow: functionArrowParts(own) });
        continue;
      }
      if (d?.type === "VariableDeclaration" && d.kind === "const" && d.declarations.every((/** @type {any} */ x) => x.id.type === "Identifier")) {
        for (const x of d.declarations) units.push({ name: x.id.name, kind: x.init.type === "ArrowFunctionExpression" ? "fn" : "const", src: text.slice(x.init.start, x.init.end), file, text, start: x.init.start });
        continue;
      }
      bad("BP103", statement.start, "a top-level statement here is an import, `const <name> = …` or `function <name>(…) { … }` (no let, var, class, destructuring, default export or bare statement)");
    }
    return { file, units, imports };
  });

  const byFile = new Map(files.map((f) => [f.file, f]));
  /** @type {Map<string, Unit>} */
  const byName = new Map();
  for (const u of files.flatMap((f) => f.units)) {
    const first = byName.get(u.name);
    if (first) problems.push({ code: "BP104", file: u.file, line: placeOf(u, 0).line, message: `'${u.name}' is also declared in ${first.file}` });
    else byName.set(u.name, u);
  }
  for (const f of files) {
    for (const i of f.imports) {
      const from = byFile.get(i.from);
      if (!from) { problems.push({ code: "BP102", file: f.file, line: i.line, message: `there is no file ${i.from}` }); continue; }
      for (const n of i.names) if (!from.units.some((u) => u.name === n)) problems.push({ code: "BP105", file: f.file, line: i.line, message: `${i.from} declares no '${n}'` });
    }
    const imported = new Set(f.imports.flatMap((i) => i.names));
    for (const u of f.units) {
      for (const n of refsOf(u, byName)) {
        if (byName.get(n)?.file !== f.file && !imported.has(n)) problems.push({ code: "BP106", file: f.file, line: placeOf(u, 0).line, message: `'${u.name}' reads '${n}', declared in ${byName.get(n)?.file}: import it` });
      }
    }
  }

  /** @type {Unit[]} */
  const units = [];
  const done = new Set();
  const visit = (/** @type {string} */ file) => {
    if (done.has(file)) return;
    done.add(file);
    const f = byFile.get(file);
    if (!f) return;
    for (const i of f.imports) visit(i.from);
    units.push(...f.units);
  };
  for (const f of files) visit(f.file);
  return { units, problems };
}

/** The other units a unit names. @param {Unit} u @param {Map<string, Unit>} byName @returns {string[]} */
function refsOf(u, byName) {
  const names = [...byName.keys()].filter((n) => n !== u.name);
  try { return topLevelRefs(u.src, names); } catch { return []; }
}

/**
 * The units an entry reaches, itself included, in `units` order: an entry is judged by its own code, so a mistake in
 * a function it never calls does not refuse it.
 * @param {Unit[]} units @param {string} name
 */
export function reachedBy(units, name) {
  const byName = new Map(units.map((u) => [u.name, u]));
  const seen = new Set();
  const stack = byName.has(name) ? [name] : [];
  while (stack.length) {
    const n = /** @type {string} */ (stack.pop());
    if (seen.has(n)) continue;
    seen.add(n);
    stack.push(...refsOf(/** @type {Unit} */ (byName.get(n)), byName));
  }
  return units.filter((u) => seen.has(u.name));
}
