// The workbench language dogfood's check: node check.js <leg dir>
// The legs are on paper (kit/workbench is not built), so it parses each file handed in and reports what rules.md and
// the draft API forbid. It builds nothing and judges no meaning. A leg runs it from a snapshot (setup.js), and every
// run is logged with the files as they were, so what a leg first wrote is kept though the check made it change.

import { appendFileSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseModule, walkNodes } from "../../kit/parse/module.js";
import { TASKS } from "./tasks.js";

/** @typedef {{ rule: string, file: string, line: number, message: string }} Violation */
/**
 * What the integrator reads by hand, counted; never shown to the leg.
 * @typedef {{ treeLiteral?: boolean, hits?: string[], partPage?: boolean, clock?: string | null, wireEach?: number, leave?: number, keys?: string[] }} Observed
 */

const GENERATED = ["editor", "diagnostics", "controls", "params", "readouts", "traces", "state", "text"];
const CALLS = ["part", "wire", "wireEach", "leave", "edge", "clock", "show"];
/** The arguments of each call that take a handle or a Program. */
const HANDLE_ARGS = /** @type {Record<string, number[]>} */ ({ part: [0], wire: [0, 1], wireEach: [0], leave: [0], edge: [0, 1] });
const OLD_CALLS = ["compose", "callGlue", "tabs", "split", "stack"];
const HANDLE_TEXT = /^[A-Za-z_$][\w$]*\.(out|in|frame|param|view)\.[\w$]/;
const HITS = ["marked", "all", "none"];
/** The keys whose presence in a package the integrator reads for. */
const KEYS = ["required", "default", "delivery", "extent", "edges", "frame", "controls", "hits", "demand"];
const DEFINES = /** @type {Record<string, string>} */ ({ "gauge.dialect.js": "defineDialect", "gauge.grammar.js": "defineGrammar", "gauge.ui.js": "defineUI", "gauge.runtime.js": "defineRuntime" });

/** @param {any} n @returns {string | null} a string literal's or a plain template's text */
const textOf = (n) => (n?.type === "Literal" && typeof n.value === "string" ? n.value : n?.type === "TemplateLiteral" ? n.quasis.map((/** @type {any} */ q) => q.value.cooked).join("${…}") : null);
/** @param {any} p @returns {string | null} an object property's key, when the text says it */
const keyOf = (p) => (p?.type !== "Property" || p.computed ? null : p.key.type === "Identifier" ? p.key.name : textOf(p.key));
/** @param {any} root @returns {any[]} */
const nodesOf = (root) => {
  /** @type {any[]} */
  const all = [];
  walkNodes(root, (n) => all.push(n));
  return all;
};

/**
 * @param {keyof typeof TASKS} name @param {Record<string, string>} files  the leg's files by name
 * @param {{ defineNames: string[] }} options  the names kit/define exports
 * @returns {{ violations: Violation[], observed: Observed }}
 */
export function checkHandIn(name, files, { defineNames }) {
  const task = TASKS[name];
  /** @type {Violation[]} */
  const violations = [];
  /** @type {Observed} */
  const observed = {};
  /** @param {string} rule @param {string} file @param {any} node @param {string} message */
  const say = (rule, file, node, message) => violations.push({ rule, file, line: node?.loc?.start.line ?? 1, message });

  for (const file of task.files) if (!Object.hasOwn(files, file)) say("file", file, null, `${file} is not in your folder`);
  const listed = task.files.filter((f) => Object.hasOwn(files, f));
  const more = task.kind === "authoring" ? Object.keys(files).filter((f) => f.endsWith(".js") && !task.files.includes(f)).sort() : [];
  /** @type {Set<string>} */
  const keys = new Set();
  for (const file of [...listed, ...more]) {
    let tree;
    try { tree = parseModule(files[file]); } catch (e) {
      const err = /** @type {SyntaxError & { loc?: { line: number } }} */ (e);
      say("parse", file, { loc: { start: { line: err.loc?.line ?? 1 } } }, `not an ES module: ${err.message}`);
      continue;
    }
    if (task.kind === "composing") checkWorkbench(task, file, tree, say, observed);
    else {
      checkPackageFile(file, tree, defineNames, say);
      for (const n of nodesOf(tree)) { const k = keyOf(n); if (k && KEYS.includes(k)) keys.add(k); }
    }
  }
  if (task.kind === "authoring") observed.keys = [...keys].sort();

  const report = files["REPORT.md"];
  if (report === undefined) say("report", "REPORT.md", null, "there is no REPORT.md");
  else for (const s of task.sections) if (!report.split("\n").some((l) => /^#+\s/.test(l) && l.toLowerCase().includes(s.toLowerCase()))) say("report", "REPORT.md", null, `no heading "${s}"`);
  return { violations, observed };
}

/** @param {any} tree @returns {Array<{ node: any, from: string }>} every import, static or not */
function importsOf(tree) {
  return nodesOf(tree).filter((n) => ["ImportDeclaration", "ImportExpression", "ExportNamedDeclaration", "ExportAllDeclaration"].includes(n.type) && n.source)
    .map((n) => ({ node: n, from: textOf(n.source) ?? "(not a literal)" }));
}

/** @param {any} tree @returns {any[]} the calls of a bare name */
const bareCalls = (tree) => nodesOf(tree).filter((n) => n.type === "CallExpression" && n.callee.type === "Identifier");

/**
 * A package's file: its imports, the names it takes from kit/define, and that it declares what its name says.
 * @param {string} file @param {any} tree @param {string[]} defineNames @param {(rule: string, file: string, node: any, message: string) => void} say
 */
function checkPackageFile(file, tree, defineNames, say) {
  const imports = importsOf(tree);
  for (const i of imports) if (i.from !== "kit/define" && !i.from.startsWith("./")) say("R3", file, i.node, `imports "${i.from}": a package imports kit/define and its own files`);
  for (const c of bareCalls(tree)) if (c.callee.name === "compose" || c.callee.name === "workbench") say("R2", file, c, `${c.callee.name}(…): you write a package, and compose nothing`);
  for (const i of imports) {
    if (i.from !== "kit/define") continue;
    for (const s of i.node.specifiers ?? []) if (s.type === "ImportSpecifier" && !defineNames.includes(s.imported.name)) say("R1", file, s, `kit/define has no '${s.imported.name}'`);
  }
  const want = DEFINES[file];
  if (want && !bareCalls(tree).some((c) => c.callee.name === want)) say("R1", file, null, `${file} declares nothing with ${want}`);
}

/**
 * A composing file.
 * @param {import("./tasks.js").Task} task @param {string} file @param {any} tree
 * @param {(rule: string, file: string, node: any, message: string) => void} say @param {Observed} observed
 */
function checkWorkbench(task, file, tree, say, observed) {
  const nodes = nodesOf(tree);
  const imports = importsOf(tree);
  const allowed = ["kit/workbench", ...task.packages];
  for (const i of imports) if (!allowed.includes(i.from)) say("R3", file, i.node, `imports "${i.from}": a workbench file imports ${allowed.map((a) => `"${a}"`).join(", ")}`);

  const calls = nodes.filter((n) => n.type === "CallExpression");
  for (const c of calls) {
    if (c.callee.type === "Identifier" && OLD_CALLS.includes(c.callee.name)) say("R2", file, c, `${c.callee.name}(…) is not a call of draft-api.md`);
    if (c.callee.type === "MemberExpression" && c.callee.property.name === "frame") say("R2", file, c.callee.property, ".frame(…) is not a call of draft-api.md");
  }

  const imported = (/** @type {string} */ what) => imports.flatMap((i) => i.node.specifiers ?? []).find((s) => s.imported?.name === what)?.local.name ?? what;
  const workbench = imported("workbench");
  const page = imported("page");
  /** @type {Map<string, any>} */
  const consts = new Map(nodes.filter((n) => n.type === "VariableDeclarator" && n.id.type === "Identifier" && n.init).map((n) => [n.id.name, n.init]));
  /** Whether a call chain starts at `workbench(…)`, itself or through a const that holds one. @param {any} n @param {number} [depth] @returns {boolean} */
  const ofWorkbench = (n, depth = 0) => {
    if (depth > 200) return false;
    if (n?.type === "CallExpression") return n.callee.type === "Identifier" ? n.callee.name === workbench : ofWorkbench(n.callee.object, depth + 1);
    if (n?.type === "MemberExpression") return ofWorkbench(n.object, depth + 1);
    return n?.type === "Identifier" && consts.has(n.name) && ofWorkbench(consts.get(n.name), depth + 1);
  };
  // in the order of their names in the text
  const chain = calls.filter((c) => c.callee.type === "MemberExpression" && ofWorkbench(c.callee.object)).sort((a, b) => a.callee.property.start - b.callee.property.start);

  const exported = nodes.find((n) => n.type === "ExportDefaultDeclaration")?.declaration;
  if (!exported || !/Function/.test(exported.type)) say("R1", file, exported, "a workbench file's default export is a function, as draft-api.md writes it");
  else if (!calls.some((c) => c.callee.type === "Identifier" && c.callee.name === workbench)) say("R1", file, exported, "the file opens no workbench: the Program it returns is the workbench's");

  const of = (/** @type {string} */ method) => chain.filter((c) => c.callee.property.name === method);
  for (const c of chain) {
    const method = c.callee.property.name;
    if (!CALLS.includes(method) && method !== "frame") say("R1", file, c.callee.property, `a workbench has no .${method}(…) in draft-api.md`);
  }
  const hasChain = calls.some((c) => c.callee.type === "Identifier" && c.callee.name === workbench);
  if (hasChain && !of("show").length) say("R1", file, null, "no .show(…): draft-api.md requires it");
  for (const c of of("show").slice(1)) say("R1", file, c.callee.property, "a second .show(…): draft-api.md writes it once");
  for (const c of of("clock")) if (!["display", "none"].includes(textOf(c.arguments[0]) ?? "")) say("R1", file, c.callee.property, `.clock takes "display" or "none"`);

  observed.partPage = of("part").some((c) => c.arguments[0]?.type === "Identifier" && c.arguments[0].name === page);
  observed.clock = textOf(of("clock")[0]?.arguments[0]);
  observed.wireEach = of("wireEach").length;
  observed.leave = of("leave").length;
  observed.hits = [];
  observed.treeLiteral = true;

  /** The nodes a rule about text has judged, so none is reported twice. @type {Set<any>} */
  const text = new Set();
  /** @param {any} n @param {string} message */
  const asText = (n, message) => { if (!text.has(n)) { text.add(n); say("R4", file, n, message); } };

  // page: a word, never a part; its outputs only as a wire's first argument
  const wired = new Set(of("wire").map((c) => c.arguments[0]));
  for (const c of of("part")) if (c.arguments[0]?.type === "Identifier" && c.arguments[0].name === page) say("R1", file, c.arguments[0], "page handed to .part: draft-api.md says page is not a part");
  const pageOut = (/** @type {any} */ n) => n?.type === "MemberExpression" && n.object.type === "MemberExpression" && n.object.object.name === page && n.object.property.name === "out";
  // with no workbench there is no wire for it to be in, and that is said already
  for (const n of nodes) if (hasChain && pageOut(n) && !wired.has(n)) say("R1", file, n, "page.out.<control> is written only as a wire's first argument");

  for (const c of chain) {
    for (const i of HANDLE_ARGS[c.callee.property.name] ?? []) {
      const s = textOf(c.arguments[i]);
      if (s !== null) asText(c.arguments[i], `.${c.callee.property.name}: "${s}" is text where a handle or a Program goes`);
    }
  }

  /** @param {any} n @param {"cell" | "view"} place @param {number} [depth] */
  const cell = (n, place, depth = 0) => {
    if (!n || depth > 60) return;
    const s = textOf(n);
    if (s !== null) {
      if (place === "view") asText(n, `"${s}" is text where a view's handle goes`);
      else if (!GENERATED.includes(s)) asText(n, `"${s}" is no view the page makes itself, and a view or a part is named by its handle`);
    } else if (n.type === "ArrayExpression") for (const e of n.elements) cell(e, place, depth + 1);
    else if (n.type === "SpreadElement" || n.type === "CallExpression") observed.treeLiteral = false;
    else if (n.type === "Identifier") {
      const init = consts.get(n.name);
      if (init?.type === "ObjectExpression" || init?.type === "ArrayExpression") { observed.treeLiteral = false; cell(init, place, depth + 1); }
    } else if (n.type === "ConditionalExpression") { observed.treeLiteral = false; cell(n.consequent, place, depth + 1); cell(n.alternate, place, depth + 1); }
    else if (n.type === "ObjectExpression") {
      for (const p of n.properties) {
        if (p.type === "SpreadElement") { observed.treeLiteral = false; continue; }
        const k = keyOf(p);
        if (k === "stack") cell(p.value, "view", depth + 1);
        else if (k === "view") cell(p.value, "view", depth + 1);
        else if (k === "tabs" || k === "cell" || k === "items") cell(p.value, "cell", depth + 1);
        else if (k === "hits") {
          const h = textOf(p.value);
          if (h !== null) observed.hits?.push(h);
          if (h === null || !HITS.includes(h)) say("R1", file, p.value, `hits is "marked", "all" or "none"`);
        }
      }
    }
  };
  for (const c of of("show")) cell(c.arguments[0], "cell");

  for (const n of nodes) {
    const s = textOf(n);
    if (s !== null && HANDLE_TEXT.test(s)) asText(n, `"${s}" names a handle as text: write the handle`);
  }
}

/** @param {string[]} argv @returns {number} */
function main(argv) {
  if (argv.length !== 1) { console.log("usage: check.sh    (reads the files in your folder)\n\nExit 0: nothing forbidden found. 1: violations. 2: bad invocation."); return 2; }
  const dir = resolve(argv[0]);
  const here = fileURLToPath(new URL(".", import.meta.url));
  const { task, defineNames } = JSON.parse(readFileSync(join(here, "leg.json"), "utf8"));
  const files = Object.fromEntries(readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isFile() && (e.name.endsWith(".js") || e.name === "REPORT.md"))
    .map((e) => [e.name, readFileSync(join(dir, e.name), "utf8")]));
  const { violations, observed } = checkHandIn(task, files, { defineNames });
  for (const v of violations) console.log(`${v.file}:${v.line}: ${v.rule}: ${v.message}`);
  console.log(`${violations.length} violation${violations.length === 1 ? "" : "s"}. This check only reads your files: it runs none of them.`);
  const log = process.env.WBLANG_TRIAL_LOG;
  if (log) appendFileSync(log, `${JSON.stringify({ time: new Date().toISOString(), violations, observed, files })}\n`);
  return violations.length ? 1 : 0;
}

// by its real path: a link on the way (macOS's /var) would else leave the check unrun, which reads as a pass
if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) process.exitCode = main(process.argv.slice(2));
