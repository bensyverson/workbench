// The spans put into a COPY of the kit's modules, so the page's time can be told apart: nothing here changes the
// repository's code. Each patch names a text that must be in its file exactly once, so a change to the kit that moves
// a place is a loud failure, not a span silently gone.

/**
 * `find` is replaced by `with`; `line` wraps the whole line holding it in a span (the line must be a statement of its
 * own), and `off` names a switch that leaves the line out of a counterfactual run.
 * @typedef {{ file: string, find: string, with: string } | { file: string, line: string, span: string, off?: string }} Patch
 */

/** The text of a call to `code` inside a span. @param {string} name @param {string} code */
const span = (name, code) => `globalThis.__stall.span(${JSON.stringify(name)}, () => ${code})`;

/** A `find` patch that puts the expression `find` in a span. @param {string} file @param {string} find @param {string} name @returns {Patch} */
const around = (file, find, name) => ({ file, find, with: span(name, find) });

/** @type {readonly Patch[]} */
export const PATCHES = [
  { file: "kit/page/page.js", find: "if (wall > 0) driver.frame(wall);", with: `if (wall > 0) ${span("run: driver, other", "driver.frame(wall)")};` },
  { file: "kit/run/driver.js", find: "      pendingWall += wall;\n      let target = roundMs(ideal);\n      const most = limit();\n      if (cmp(target, most) > 0) { target = most; pendingCapped = true; ideal = toNumber(target); }\n      if (cmp(target, run.T) <= 0 || cmp(sub(target, run.lastFrame), MIN_FRAME) < 0) return null;", with: "      pendingWall += wall;\n      let target = roundMs(ideal);\n      const most = limit();\n      if (cmp(target, most) > 0) { target = most; pendingCapped = true; ideal = toNumber(target); }\n      if (cmp(target, run.T) <= 0 || cmp(sub(target, run.lastFrame), MIN_FRAME) < 0) return null;\n      if (pendingCapped) globalThis.__stall.capped();" },
  around("kit/run/scheduler.js", "runStep(p, { T: toNumber(T), dt, inputs: Object.freeze(inputs), values, dev })", "run: the program's step"),
  around("kit/run/scheduler.js", "commitState(p, r.state, values)", "run: commit a state"),
  { file: "kit/run/scheduler.js", line: "hashes.push({ T: qText(T)", span: "run: state hash" },
  { file: "kit/run/scheduler.js", line: ">= 0) checkpoints.take();", span: "run: checkpoint" },
  {
    file: "kit/run/run-api.js",
    find: "get log() { return { header: { name: composed.name, seed: header.seed, frames: header.frames, catchUp: qText(catchUp), params: header.params }, inputs: inputs.map((e) => ({ ...e, T: qText(e.T) })) }; },",
    with: `get log() { return ${span("copy of the input log", "({ header: { name: composed.name, seed: header.seed, frames: header.frames, catchUp: qText(catchUp), params: header.params }, inputs: inputs.map((e) => ({ ...e, T: qText(e.T) })) })")}; },`,
  },
  { file: "kit/page/host/session.js", find: "try { options.onFrame?.(snapshot()); said = null; }", with: `try { const taken = ${span("snapshot (tiles, series)", "snapshot()")}; ${span("on frame, other", "options.onFrame?.(taken)")}; said = null; }` },
  around("kit/core/core.js", "changed(snapshot.status)", "diagnostics list (each frame)"),
  { file: "kit/core/editor.js", find: "const r = now.session ? now.session.install(next, installed)", with: `const r = now.session ? ${span("apply: put in the run", "now.session.install(next, installed)")}` },
  { file: "kit/core/load.js", find: "for (const d of await env.renderCheck(out, env.importUrl, scope))", with: `for (const d of await ${span("apply or load: render check (sync start)", "env.renderCheck(out, env.importUrl, scope)")})` },
  around("kit/page/host/main.js", "views?.frame()", "views"),
  { file: "kit/page/host/main.js", find: "  function panels(snap) {\n", with: `  function panels(snap) { ${span("panels, other", "panelsOnce(snap)")}; }\n  function panelsOnce(snap) {\n` },
  { file: "kit/page/host/main.js", line: "if (tiles) refill(tiles", span: "panels: tiles", off: "tiles" },
  { file: "kit/page/host/main.js", line: "if (tr) fillTraces(tr, p, session);", span: "panels: trace charts", off: "traces" },
  { file: "kit/page/host/main.js", find: "text = session.why();", with: `text = globalThis.__stall.off("why") ? "" : ${span("panels: why", "session.why()")};` },
];

/** @param {string} text @param {string} part @returns {number} */
const count = (text, part) => text.split(part).length - 1;

/**
 * A file's text with its patches in.
 * @param {string} file  its path from the repository root @param {string} text @param {readonly Patch[]} [patches]
 */
export function patched(file, text, patches = PATCHES) {
  let out = text;
  for (const p of patches) {
    if (p.file !== file) continue;
    const at = "line" in p ? p.line : p.find;
    const n = count(out, at);
    if (n !== 1) throw new Error(`stall-probe: ${file} holds ${JSON.stringify(at)} ${n} times, and its patch needs it once: update scripts/stall-probe/instrument.js`);
    if (!("line" in p)) {
      out = out.replace(p.find, () => p.with);
      continue;
    }
    out = out.split("\n").map((line) => {
      if (!line.includes(p.line)) return line;
      const indent = /^\s*/.exec(line)?.[0] ?? "";
      const guard = p.off ? `if (!globalThis.__stall.off(${JSON.stringify(p.off)})) ` : "";
      return `${indent}${guard}globalThis.__stall.span(${JSON.stringify(p.span)}, () => { ${line.slice(indent.length)} });`;
    }).join("\n");
  }
  return out;
}
