#!/usr/bin/env node
// The GPU dogfood's check of a leg's file: `wb bench check` (the checker and the `gpu` subset's R codes), then `wb gpu`
// (the shader the GPU would run and the interpreter's pixels, where the checker leaves aggregates to the lowering),
// each finding sorted into KNOWN GAP (the draft says it is not built: not the leg's error) or REAL, then the shapes the
// task asks for, read from the text.
//   KNOWN GAP   E001 on a line with `f32 in <lo>...<hi>` (does not parse yet; the file is then checked again as a shadow
//               copy with that range taken off, and findings on `f32 in` or `.clamped(` lines are gaps); R007 on a
//               conversion to an integer (`int(…)`, `u32(…)`) or an index (every trapping operation is refused, proven
//               or not, until the `proof` leaf); R002 "has no form on the GPU" for a record, tuple, list, enum, union
//               or optional (leaf `aggregates`)
//   REAL        everything else, wrapping operators and f64 included: the leg's to fix
// Usage: gpu-check.mjs <wb> <task: texture | lens | plot> <leg folder> <grid>      Exit 1 on a REAL finding or a missing shape.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, rmSync } from "node:fs";

const [wb, task, leg, grid] = process.argv.slice(2);
const file = `${task}.bench`;
const shadowName = `zz-shadow-${task}.bench`;
const lines = readFileSync(`${leg}/${file}`, "utf8").split("\n");

function run(args) {
  try {
    return { code: 0, out: execFileSync(wb, args, { cwd: leg, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }) };
  } catch (e) {
    return { code: e.status ?? 5, out: `${e.stdout ?? ""}${e.stderr ?? ""}` };
  }
}
const parse = (s) => { try { return JSON.parse(s); } catch { return null; } };

const CONVERSION = /`(?:int|u32|i32|u8|u16|i16)\(/;
const INDEX = /`[\w.]+\[[^`]*\]`/;
const gapCheck = (d, line, shadow) =>
  (d.code === "E001" && /\bf32\s+in\b/.test(line)) ||
  (shadow && /\bf32\s+in\b|\.clamped\(/.test(line)) ||
  (d.code === "R007" && (CONVERSION.test(d.message) || INDEX.test(d.message)));

const gaps = [];
const real = [];
const take = (d, lineText, shadow) => {
  const row = { where: `${file}:${d.loc?.start?.line ?? 0}:${d.loc?.start?.column ?? 0}`, code: d.code, message: d.message, tip: d.tip, line: lineText.trim() };
  (gapCheck(d, lineText, shadow) ? gaps : real).push(row);
};

console.log("== wb bench check");
let checked = run(["bench", "check", file, "--json"]);
let doc = parse(checked.out);
let shadow = false;
if (!doc) {
  real.push({ where: file, code: "-", message: `the checker printed no JSON:\n${checked.out}`, tip: "", line: "" });
} else {
  const diags = (d) => (d.diagnostics ?? []).filter((x) => x.severity !== "warning");
  const parseGap = diags(doc).some((d) => d.code === "E001" && /\bf32\s+in\b/.test(lines[(d.loc?.start?.line ?? 1) - 1] ?? ""));
  if (parseGap) {
    // `f32 in <lo>...<hi>` does not parse, which stops the checker before it reads anything else: check a copy with the range off.
    shadow = true;
    const copy = lines.map((l) => l.replace(/\bf32\s+in\s+[^=\n,)]*?(?=\s*(?:=|,|\)|$))/g, "f32")).join("\n");
    writeFileSync(`${leg}/${shadowName}`, copy);
    for (const d of diags(doc)) take(d, lines[(d.loc?.start?.line ?? 1) - 1] ?? "", false);
    const second = parse(run(["bench", "check", shadowName, "--json"]).out);
    rmSync(`${leg}/${shadowName}`, { force: true });
    doc = second ?? { diagnostics: [] };
    for (const d of diags(doc).filter((x) => x.file === shadowName || !x.file)) take(d, lines[(d.loc?.start?.line ?? 1) - 1] ?? "", true);
    // the first pass's parse errors were the gap; the second pass's findings are the rest
  } else {
    for (const d of diags(doc)) take(d, lines[(d.loc?.start?.line ?? 1) - 1] ?? "", false);
  }
}

// wb gpu: run for the default surface and for each `pub let <name> = <Builder>(` Program of the file.
const programs = [...lines.join("\n").matchAll(/^pub\s+let\s+(\w+)\s*(?::[^=]+)?=\s*[A-Z]\w*\s*\(/gm)].map((m) => m[1]).slice(0, 4);
const pixelRuns = [];
if (real.length === 0 && gaps.every((g) => g.code !== "E001")) {
  console.log("== wb gpu");
  const targets = programs.length > 1 ? programs.map((p) => ["--program", p]) : [[]];
  for (const extra of targets) {
    const r = run(["gpu", file, "--grid", grid, "--pixels", ...extra]);
    const label = extra.length ? `Program ${extra[1]}` : "the first Program";
    if (r.code === 0) {
      pixelRuns.push({ label, out: r.out });
    } else if (/does not check/.test(r.out)) {
      console.log(`   ${label}: not run, the file does not check yet`);
    } else {
      // "the GPU did not take surface …: R002 @a..b: msg; R007 @…: msg"
      const body = r.out.replace(/^[^:]*:\s*/, "");
      for (const part of body.split(/;\s*(?=R\d{3} @)/)) {
        const m = /^(R\d{3}) @[^:]*:\s*(.*)$/s.exec(part.trim());
        if (!m) { real.push({ where: `wb gpu (${label})`, code: "-", message: part.trim(), tip: "", line: "" }); continue; }
        const aggregate = m[1] === "R002" && /no form on the GPU/.test(m[2]);
        const trap = m[1] === "R007" && (/\bi32\(|\bu32\(|\bu8\(|\bu16\(|\bi16\(/.test(m[2]) || /an index can trap/.test(m[2]));
        (aggregate || trap ? gaps : real).push({ where: `wb gpu (${label})`, code: m[1], message: m[2], tip: "", line: "" });
      }
    }
  }
} else if (real.length === 0) {
  console.log("== wb gpu: not run, the file does not parse yet (a known gap above)");
}

const show = (r) => `  ${r.where} ${r.code} ${r.message}` + (r.tip ? `\n    tip: ${r.tip}` : "") + (r.line ? `\n    line: ${r.line}` : "");
console.log(`   KNOWN GAP (${gaps.length}): the draft says this is not built; not your error. If the line already writes the draft's route, move on; say in your report what you did`);
for (const g of gaps) console.log(show(g));
if (shadow) console.log("   NOTE: the file did not parse (an `f32 in` range), so the findings above come from a copy with the range taken off");
console.log(`   REAL (${real.length}): yours to fix`);
for (const r of real) console.log(show(r));

// What `wb gpu` drew: the uniforms the shader takes and how many different colors the pixels hold.
const flat = [];
for (const { label, out } of pixelRuns) {
  const table = out.split("\n");
  const start = table.findIndex((l) => l.startsWith("uniforms"));
  const reference = table.findIndex((l) => l.startsWith("reference"));
  console.log(`   ${label}: ${table[0].replace(/^gpu [^:]*:\s*/, "")}`);
  if (start >= 0) console.log(table.slice(start, reference > start ? reference : undefined).filter((l) => /^\s+u_/.test(l)).map((l) => `     ${l.trim()}`).join("\n") || "     (no uniforms of its own)");
  const colors = new Set();
  for (const l of table.slice(reference + 1)) {
    const m = /^\s*\((\d+), (\d+)\)\s+(\S+ \S+ \S+ \S+)/.exec(l);
    if (m) colors.add(m[3]);
  }
  console.log(`     ${colors.size} different colors on the ${grid} grid`);
  if (colors.size < 2) flat.push(label);
}
for (const label of flat) real.push({ where: `wb gpu (${label})`, code: "-", message: "the picture is one flat color on the grid: nothing is drawn", tip: "", line: "" });
if (flat.length) console.log(`   FINDING: ${flat.join(", ")}: one flat color on the grid`);

// What the task asks, from the text with comments dropped.
const code = lines.map((l) => l.replace(/\/\/.*$/, "")).join("\n");
const count = (re) => (code.match(re) ?? []).length;
const missing = [];
const want = (ok, what) => { if (!ok) missing.push(what); };
want(/\bsurface\s*\(/.test(code), "a `surface(…)` node in a view");
want(/\bpub\s+ui\s+\w+/.test(code), "a `pub ui <builder> { … }` block");
if (task !== "lens") want(count(/\bParam\s*</g) >= 2, "at least two params (`Param<…>` fields of the builder)");
if (task === "lens") want(/\.value\b/.test(code), "the f-number's `.value` read (a param the shader depends on)");
if (task === "texture") want(/\bgpu\s*\(/.test(code), "the `gpu` word on a function type (the Program holds the shader as a field)");
if (task === "lens") want(/\buse\s+"lensbench"/.test(code), "`use \"lensbench\"` (the fixture package)");
if (task === "plot") want(count(/\bbind\s*\(/g) >= 2, "at least two sliders (`bind(…)` of a param in an input)");
if (missing.length) {
  console.log(`   FINDING: ${file} lacks what the task asks:`);
  for (const m of missing) console.log(`     - ${m}`);
}
process.exit(real.length || missing.length ? 1 : 0);
