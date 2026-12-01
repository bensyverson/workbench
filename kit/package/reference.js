// A package's generated reference: what a composer reads to decide what to wire, without running the package's
// code (the seams draft's question 7). For now it holds the package's seams only: each output, input and frame,
// with its seam type, note, default or required, and delivery; given the runtime, each Event port's most records
// per step (so a composer can see S116 coming: ruling 7, 2026-11-26). Constructs and slots are not printed yet.

/** @import { Seams, InPort, Family } from "../define/define.js" */
/** @import { Runtime } from "../define/runtime.js" */

/** A sentence's end: the note with a final period. @param {string | null | undefined} note */
const said = (note) => (note ? `: ${note.trim().replace(/[.;:,]?$/, ".")}` : ".");

/**
 * Which way a 2-D frame runs on screen. A declaration records no direction: what holds is the kit's frame rule
 * (a view lands `extent.min` at its top left), which needs an extent.
 * @param {import("../define/define.js").Frame} f
 */
const onScreen = (f) => (f.extent
  ? `  - On screen, a view in \`${f.name}\` has the extent's min at its top left: x grows to the right and y grows downward, so a smaller y is higher.`
  : `  - No extent, so the kit fixes no direction on screen for \`${f.name}\`: only its note can say which way y grows.`);

/** @param {InPort} p @param {Runtime | null | undefined} runtime */
function inputTerms(p, runtime) {
  /** @type {string[]} */
  const terms = [];
  if (p.seam.kind === "event") {
    const d = p.delivery ?? "reliable";
    terms.push(`delivery ${typeof d === "string" ? d : `{ keepLast: ${d.keepLast} }`}`);
    const max = runtime?.events.in[p.name];
    terms.push(max === undefined ? "max per step: its runtime's (not given here)" : `at most ${max} record${max === 1 ? "" : "s"} per step`);
    if (p.record) terms.push(`its record read as \`${p.record.name}\` in ${p.record.slots.join(", ")} lambdas`);
  } else terms.push(p.required ? "required" : `default ${JSON.stringify(p.default)}`);
  return terms;
}

/**
 * A port family's line: how its members are named, then what each member is, as a port's line says it.
 * @param {Family} f @param {"out" | "in"} side @param {Runtime | null | undefined} runtime
 */
function familyLine(f, side, runtime) {
  const max = runtime?.events[side][f.name];
  const pushes = (/** @type {boolean} */ event) => (event ? ` Its runtime pushes the records each step${max === undefined ? "" : `, at most ${max} per member`}.` : "");
  if (f.family === "to") return `- \`${f.name}.<${f.of}>.<input>\`: Event, one per input of a held \`<${f.of}>\` Program that this Program names, each with that input's record${said(f.note)}${pushes(true)}`;
  const member = `- \`${f.name}.<${f.of}>\`: \`${f.seamText}\`, one per \`<${f.of}>\` the Program declares`;
  if (side === "out") return `${member}${said(f.note)}${pushes(true)}`;
  return `${member}, ${inputTerms(/** @type {InPort} */ (/** @type {unknown} */ (f)), runtime).join(", ")}${said(f.note)}`;
}

/** @param {{ name: string, version: string }} pkg @param {import("../define/define.js").Tool} tool */
function toolReference(pkg, tool) {
  const listed = (/** @type {readonly string[]} */ names) => (names.length ? names.map((n) => `\`${n}\``).join(", ") : "nothing");
  return [
    `# ${pkg.name} ${pkg.version}`, "",
    "A tool: it has no Dialect, so it is no part and nothing is wired to or from it.", "",
    `- Reads: ${listed(tool.reads)}.`, `- Does: ${listed(tool.acts)}.`, "",
    "## Views", "",
    ...Object.entries(tool.views).map(([n, v]) => `- \`${pkg.name}.view.${n}\`: a panel${v.label ? `, labeled ${JSON.stringify(v.label)}` : ""}.`), "",
  ].join("\n");
}

/**
 * The reference of a loaded package (what kit/package's loadPackage returned, or `{ name, version, dialect, runtime? }`),
 * as Markdown.
 * A tool's says instead what it is handed, what it may do and the views a workbench file places.
 * @param {{ name: string, version: string, dialect?: { seams?: Seams } | unknown, runtime?: Runtime | null | unknown, tool?: import("../define/define.js").Tool | null }} pkg
 * @returns {string}
 */
export function packageReference(pkg) {
  if (pkg.tool) return toolReference(pkg, pkg.tool);
  const seams = /** @type {{ seams?: Seams }} */ (pkg.dialect).seams;
  const lines = [`# ${pkg.name} ${pkg.version}`, ""];
  const runtime = /** @type {Runtime | null | undefined} */ (pkg.runtime);
  const out = Object.values(seams?.out ?? {}), inp = Object.values(seams?.in ?? {}), frames = Object.values(seams?.frames ?? {});
  const outFamilies = Object.values(seams?.families?.out ?? {}), inFamilies = Object.values(seams?.families?.in ?? {});
  if (!out.length && !inp.length && !frames.length && !outFamilies.length && !inFamilies.length) return [...lines, "No ports or frames: nothing can be wired to this package.", ""].join("\n");
  if (out.length || outFamilies.length) {
    lines.push("## Outputs", "");
    for (const p of out) {
      const max = runtime?.events.out[p.name];
      const pushes = p.seam.kind !== "event" ? "" : max === undefined ? " Its runtime pushes the records each step." : ` Its runtime pushes at most ${max} record${max === 1 ? "" : "s"} per step.`;
      lines.push(`- \`${p.name}\`: \`${p.seamText}\`${p.declared ? " (known when built)" : ""}${said(p.note)}${pushes}`);
    }
    lines.push(...outFamilies.map((f) => familyLine(f, "out", runtime)), "");
  }
  if (inp.length || inFamilies.length) {
    lines.push("## Inputs", "");
    for (const p of inp) lines.push(`- \`${p.name}\`: \`${p.seamText}\`, ${inputTerms(p, runtime).join(", ")}${said(p.note)}`);
    lines.push(...inFamilies.map((f) => familyLine(f, "in", runtime)), "");
  }
  lines.push("## Frames", "");
  for (const f of frames) {
    lines.push(`- \`${f.name}\`: ${f.dims} dims${f.extent ? ", with an extent (\"fit\" and \"stretch\" can use it)" : ""}${said(f.note)}`);
    if (f.dims === 2) lines.push(onScreen(f));
  }
  lines.push("- the kit's `s`: seconds, the same in every package (`f64@s`, and rates such as `vec2@<frame>/s`).", "");
  return lines.join("\n");
}
