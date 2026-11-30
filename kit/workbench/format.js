// A diagnostic of a workbench as text: its line, one line per side, then the tip as the fix line.
//
//   workbench.js:14: S251 level.out.picked cannot feed fx.in.burst: …
//     from: level.out.picked  Event<{ at: point2@cell }>  (maze 0.2.0)
//     to:   fx.in.burst       Event<{ at: point2@px }>    (particles 0.3.0)
//     fix: write .edge(level.frame.cell, fx.frame.px, "fit") (one scale, centered), or …

/** @import { WorkbenchDiagnostic, Side } from "./types.js" */

/** What a side's label prints: `level.out.picked`, `level.frame.cell`, or the part alone. @param {Side} s */
const label = (s) => (s.port !== undefined ? `${s.part}.${s.port}` : s.frame !== undefined ? `${s.part}.frame.${s.frame}` : s.part);
/** What a side's middle column prints: its seam, its dims, or what the part has. @param {Side} s */
const middle = (s) => (s.has ? `has ${s.has.join(", ") || "none"}` : s.seam ?? (s.dims !== undefined ? `${s.dims} dims` : ""));
/** @param {Side} s */
const pkg = (s) => `(${s.dialect}${s.version ? ` ${s.version}` : ""})`;

/**
 * The printed form of a diagnostic: its file alone when it has no `loc` (a host that knows the line is not the file's).
 * @param {Omit<WorkbenchDiagnostic, "loc"> & { loc?: WorkbenchDiagnostic["loc"] }} d @param {string} [base]  a URL or path prefix to drop from the file (the file's folder)
 * @returns {string}
 */
export function formatDiagnostic(d, base) {
  let file = d.file.replace(/^file:\/\//, "");
  if (base) { const b = base.replace(/^file:\/\//, ""); if (file.startsWith(b)) file = file.slice(b.length).replace(/^\//, ""); }
  const lines = [`${file}${d.loc ? `:${d.loc.start.line}` : ""}: ${d.code} ${d.message}`];
  const both = /** @type {Array<[string, Side]>} */ ([["from:", d.from], ["to:  ", d.to]].filter(([, s]) => s));
  // one port, frame or part on both sides (S253, when one Dialect's own edges disagree) is named in the message once
  const same = both.length === 2 && label(both[0][1]) === label(both[1][1]) && both[0][1].dialect === both[1][1].dialect;
  const sides = same ? [] : both;
  const width = Math.max(0, ...sides.map(([, s]) => label(s).length));
  const mid = Math.max(0, ...sides.map(([, s]) => middle(s).length));
  for (const [k, s] of sides) lines.push(`  ${k} ${label(s).padEnd(width)}  ${middle(s).padEnd(mid)}  ${pkg(s)}`.trimEnd());
  if (d.tip) lines.push(`  fix: ${d.tip}`);
  return lines.join("\n");
}
