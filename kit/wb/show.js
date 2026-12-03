// What a target is made of, each thing by the address the other verbs and a composing file take: parts, ports with
// their seams, wires, params, Controls, frames and views, and where they land (placed.js), and each tool with its views. A package, which has no parts yet, shows its reference and what it
// lists; so does a composing file that does not build, for each package it could load.

import { packageReference } from "../package/index.js";
import { familyPorts } from "../workbench/members.js";
import { isPagePart } from "../workbench/index.js";
import { openTarget } from "./target.js";
import { loadDiagnostic } from "./diagnostic.js";
import { declaredViews } from "./views.js";
import { placedOf, frameText, edgeRow, stackText } from "./placed.js";
import { failure } from "./format.js";

/** @typedef {{ address: string, side: "out" | "in", seam: string, note?: string, required?: boolean }} PortShown */
/** @typedef {{ name: string, package: string, version: string, ports: PortShown[], params: Array<{ address: string, value: unknown, min?: number, max?: number, options?: unknown[] }>, frames: import("./placed.js").FrameShown[], views: Array<{ address: string, kind: import("./views.js").ViewKind, frame?: string }> }} PartShown */
/** @typedef {{ part: string, name: string, kind: string, address: string | null, to?: string, keys?: Array<{ key: string, to?: string }> }} ControlShown  `address` null: nothing is wired from it; `to`: the address its release writes; `keys`: a keyed one's instances for the part's record */
/**
 * @typedef {object} Shown
 * @property {string} target
 * @property {boolean} built  false: the composing file or the example did not build
 * @property {import("./diagnostic.js").Diagnostic[]} diagnostics
 * @property {PartShown[]} parts
 * @property {Array<{ name: string, version: string, reads: readonly string[], acts: readonly string[], views: string[] }>} tools
 *   each tool a built composing file loaded, with the addresses its views are placed by
 * @property {string[]} wires  each wire's plan line, with its conversions
 * @property {ControlShown[]} controls
 * @property {import("./placed.js").EdgeShown[]} edges  each Dialect's own, then each `.edge`
 * @property {import("./placed.js").StackShown[]} stacks  each view of each stack, where it lands
 * @property {Array<{ package: string, reference: string, controls: string[], views: string[], examples: string[], tests: string[] }>} packages
 *   given when there are no parts to show
 */

/** @param {any} loaded  @param {any} part  a composed part @returns {PortShown[]} */
export function portsOf(loaded, part) {
  const pkg = loaded.packages.find((/** @type {any} */ p) => p.name === part.dialect).loaded;
  const seams = pkg.dialect.seams;
  /** A `to` member's input, as the part it names declares it. @param {any} to */
  const named = (to) => {
    const other = loaded.composed.parts.find((/** @type {any} */ p) => p.name === to.part);
    const theirs = other && loaded.packages.find((/** @type {any} */ p) => p.name === other.dialect)?.loaded.dialect.seams;
    return theirs && (to.member === undefined ? theirs.in[to.name] : theirs.families?.in?.[to.name]);
  };
  const members = seams.families ? pkg.grammar.lower(part.record).seams?.families : undefined;
  return /** @type {const} */ (["out", "in"]).flatMap((side) => {
    const family = familyPorts(seams.families?.[side] ?? {}, members?.[side] ?? {}, named);
    return Object.entries(/** @type {Record<string, any>} */ ({ ...seams[side], ...family })).map(([name, p]) => ({
      address: `${part.name}.${side}.${name}`, side,
      seam: p.seamText ?? "an input no part here has",
      ...(p.note ? { note: p.note } : {}),
      ...(side === "in" && p.required ? { required: true } : {}),
    }));
  });
}

/**
 * A keyed Control's instances for the part's record, each with the address its release writes. None when the UI cannot
 * be read against the record, which the load reports.
 * @param {any} ui @param {any} part @param {string} name @returns {Array<{ key: string, to?: string }>}
 */
function keysOf(ui, part, name) {
  try {
    return (ui.compile(part.record).instances[name] ?? []).map((/** @type {any} */ i) => ({ key: i.key, ...(typeof i.to === "string" ? { to: `${part.name}.${i.to}` } : {}) }));
  } catch { return []; }
}

/** @param {any} loaded @returns {Pick<Shown, "parts" | "controls" | "edges" | "stacks">} */
function partsOf(loaded) {
  const placed = placedOf(loaded);
  const composed = loaded.composed;
  const page = composed.parts.find(isPagePart)?.controls ?? {};
  const views = declaredViews(loaded);
  /** @type {ControlShown[]} */
  const controls = [];
  const parts = composed.parts.filter((/** @type {any} */ p) => !isPagePart(p)).map((/** @type {any} */ p) => {
    const pkg = loaded.packages.find((/** @type {any} */ x) => x.name === p.dialect).loaded;
    for (const [name, decl] of Object.entries(/** @type {Record<string, any>} */ (pkg.ui?.controls ?? {}))) {
      const shared = composed.wires.some((/** @type {any} */ w) => w.from === `page.out.${name}` && w.to.startsWith(`${p.name}.in.`));
      // one with `to` and no input is on the page with no wire
      const wired = Object.hasOwn(page, `${p.name}.${name}`) || decl.local ? `${p.name}.${name}` : shared ? name : undefined;
      const to = decl.decl?.to;
      controls.push({ part: p.name, name, kind: decl.kind, address: wired === undefined ? null : `page.out.${wired}`, ...(typeof to === "string" ? { to: `${p.name}.${to}` } : {}), ...(decl.keyed ? { keys: keysOf(pkg.ui, p, name) } : {}) });
    }
    return {
      name: p.name, package: p.dialect, version: pkg.version,
      ports: portsOf(loaded, p),
      params: Object.entries(/** @type {Record<string, any>} */ (p.record?.params ?? {})).map(([name, d]) => ({ address: `${p.name}.param.${name}`, value: d.value, ...(d.min === undefined ? {} : { min: d.min }), ...(d.max === undefined ? {} : { max: d.max }), ...(d.options === undefined ? {} : { options: d.options }) })),
      frames: placed.framesOf(p.name),
      views: views.filter((v) => v.part === p.name).map((v) => {
        const frame = placed.drawsIn(v.ui, v.part, v.view);
        return { address: v.address, kind: v.kind, ...(frame ? { frame } : {}) };
      }),
    };
  });
  return { parts, controls, edges: placed.edges, stacks: placed.stacks };
}

/** @param {any} loaded @returns {Shown["tools"]} */
const toolsOf = (loaded) => loaded.packages.filter((/** @type {any} */ p) => p.loaded.tool).map((/** @type {any} */ p) => {
  const tool = p.loaded.tool;
  return { name: tool.name, version: p.loaded.version, reads: tool.reads, acts: tool.acts, views: Object.keys(tool.views).map((v) => `${tool.name}.view.${v}`) };
});

/** @param {any} pkg  the loader's HostPackage @param {string} root */
const packageOf = (pkg, root) => ({
  package: pkg.name,
  reference: packageReference(pkg.loaded),
  controls: Object.entries(/** @type {Record<string, any>} */ (pkg.loaded.ui?.controls ?? {})).map(([name, d]) => `${name} (${d.kind})`),
  views: Object.entries(/** @type {Record<string, any>} */ (pkg.loaded.ui?.views ?? pkg.loaded.tool?.views ?? {})).map(([name, d]) => `${name} (${typeof d.render === "string" ? "render" : typeof d.panel === "string" ? "panel" : "custom element"})`),
  examples: pkg.loaded.examples.map((/** @type {string} */ e) => `${root}/${e}`),
  tests: (pkg.loaded.tests ?? []).map((/** @type {any} */ t) => String(t.name)),
});

/**
 * @param {import("./open.js").Source | import("./target.js").PackageSource} source
 * @param {import("../core/load.js").LoadEnv} env
 * @returns {Promise<Shown>}
 */
export async function show(source, env) {
  const { target, roots, loaded, built } = await openTarget(source, env);
  const made = loaded.composed ? partsOf(loaded) : { parts: [], controls: [], edges: [], stacks: [] };
  return {
    target, built,
    diagnostics: loaded.diagnostics.map((d) => loadDiagnostic(d, roots, loaded)),
    ...made,
    tools: loaded.composed ? toolsOf(loaded) : [],
    wires: loaded.composed ? loaded.plan : [],
    packages: loaded.composed ? [] : loaded.packages.map((p) => packageOf(p, roots[p.label] ?? p.label)),
  };
}

/** @param {Shown} s */
export function formatShow(s) {
  /** @type {Array<[string, string, string]>} */
  const rows = [];
  const add = (/** @type {string} */ kind, /** @type {string} */ address, what = "") => rows.push([kind, address, what]);
  for (const p of s.parts) {
    add("part", p.name, `${p.package} ${p.version}`);
    for (const x of p.ports) add(`  ${x.side}`, x.address, `${x.seam}${x.required ? " (required)" : ""}`);
    for (const x of p.params) add("  param", x.address, `${JSON.stringify(x.value)}${x.min === undefined && x.max === undefined ? "" : ` (${x.min ?? ""} to ${x.max ?? ""})`}${x.options ? ` of ${x.options.map((o) => JSON.stringify(o)).join(", ")}` : ""}`);
    for (const x of p.frames) add("  frame", x.address, frameText(x));
    for (const x of p.views) add("  view", x.address, `${x.kind === "element" ? "custom element" : x.kind}${x.frame ? `, draws in ${x.frame}` : ""}`);
  }
  for (const t of s.tools) {
    add("tool", t.name, `${t.name} ${t.version}: reads ${t.reads.join(", ") || "nothing"}; acts ${t.acts.join(", ") || "none"}`);
    for (const v of t.views) add("  view", v, "panel");
  }
  for (const c of s.controls) {
    add("control", c.address ?? `(${c.part} declares ${c.name})`, c.address === null ? `${c.kind}, nothing is wired from it` : `${c.kind}, ${c.part}'s ${c.name}${c.to ? `, writes ${c.to}` : ""}${c.keys ? ", keyed" : ""}`);
    for (const k of c.keys ?? []) add("  key", JSON.stringify(k.key), k.to ? `writes ${k.to}` : "");
  }
  const width = Math.max(0, ...rows.filter((r) => r[0].startsWith(" ")).map((r) => r[1].length));
  const stackWidth = Math.max(0, ...s.stacks.map((x) => x.view.length));
  return [
    ...s.diagnostics.map((d) => d.text),
    ...rows.map(([kind, address, what]) => `${kind.padEnd(9)} ${what ? `${address.padEnd(width)}   ${what}` : address}`),
    ...s.wires.map((w) => `wire      ${w}`),
    ...s.edges.map((e) => `edge      ${edgeRow(e)}`),
    ...s.stacks.map((x) => `stacked   ${x.view.padEnd(stackWidth)}   ${stackText(x)}`),
    ...s.packages.flatMap((p) => [
      p.reference.replace(/\n+$/, ""),
      ...p.examples.map((e) => `example   ${e}`),
      ...p.tests.map((t) => `test      ${t}`),
    ]),
  ].map((row) => `${row}\n`).join("");
}

/** @param {Shown} s @returns {import("./format.js").Envelope} */
export function showEnvelope(s) {
  if (!s.built) return failure("does_not_build", `${s.target} does not build, so only what loaded is shown`, "fix the diagnostics listed, then show it again", s);
  return { ok: true, result: s, warnings: [] };
}
