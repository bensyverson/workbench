// What a leg is handed, by form: its folder, its documents and nothing of the other form's; the documents made from
// the kit's (the Seams section, the semantics page, the package references) are current; and the brief, the task and
// the rules are the same text for both forms and hold no line of either form's code.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { setupLeg, documents, seamsSection, seamsForDialect, packageReferences, FORMS, PACKAGES, MODULES, FROZEN } from "../setup.js";
import { semantics, DROPPED_CODES } from "../semantics.js";
import { REPORT_SECTIONS, CODES } from "../checker/leg.js";
import { reference } from "../leg-fixture.js";

const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const read = (/** @type {string} */ p) => readFileSync(here(p), "utf8");
/** Every file under a folder, by relative path. @param {string} dir @returns {Record<string, string>} */
function tree(dir) {
  /** @type {Record<string, string>} */
  const out = {};
  const walk = (/** @type {string} */ d) => { for (const f of readdirSync(d)) { const p = join(d, f); if (statSync(p).isDirectory()) walk(p); else out[relative(dir, p)] = readFileSync(p, "utf8"); } };
  walk(dir);
  return out;
}
/** A fresh leg's files. @param {import("../setup.js").Form} form */
async function legFiles(form) {
  const dir = mkdtempSync(join(tmpdir(), `workbench-trial-setup-${form}-`));
  try { await setupLeg(dir, form); return { dir, files: tree(dir) }; } finally { rmSync(dir, { recursive: true, force: true }); }
}

test("a leg's folder holds the task, the rules, the packages, check.sh and its form's documents, and nothing else", async () => {
  const common = ["check.sh", "rules.md", "task.md", "docs/README.md", "docs/kit/API-seams.md", ...PACKAGES.map((n) => `docs/packages/${n}.md`)];
  const own = { glue: ["docs/kit/compose/README.md"], dialect: ["docs/workbench/reference.md", "docs/workbench/semantics.md"] };
  for (const form of FORMS) {
    const { dir, files } = await legFiles(form);
    const outside = Object.keys(files).filter((f) => !PACKAGES.some((n) => f.startsWith(`${n}/`)));
    assert.deepEqual(outside.sort(), [...common, ...own[form]].sort(), form);
    for (const n of PACKAGES) assert.deepEqual(Object.fromEntries(Object.entries(files).filter(([f]) => f.startsWith(`${n}/`)).map(([f, t]) => [f.slice(n.length + 1), t])), tree(join(FROZEN, n)));
    assert.match(files["check.sh"], new RegExp(`--form ${form} ${dir.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\n$`));
    assert.equal(files["docs/kit/compose/README.md"] ?? null, form === "glue" ? read("../../../kit/compose/README.md") : null);
    await assert.rejects(setupLeg(dir, form).then(() => setupLeg(dir, form)), /already holds a leg/);
    rmSync(dir, { recursive: true, force: true });
  }
});

test("neither form's leg holds the other form's surface, the reference solution, or a path into the spike or kit/compose's source", async () => {
  const glue = (await legFiles("glue")).files, dialect = (await legFiles("dialect")).files;
  const text = (/** @type {Record<string, string>} */ files) => Object.entries(files).filter(([f]) => f !== "check.sh").map(([, t]) => t).join("\n");
  // the Dialect form's documents never spell the glue's builder, and the glue's never the workbench Program's
  // (but for the row of G107, the code that answers the glue's verb)
  assert.doesNotMatch(text(dialect).replace(/\| G107 \|[^\n]*/, ""), /\bcompose\(|\.frame\(|from "kit\/compose"|scanGlue|callGlue|rewriteGlue/);
  assert.doesNotMatch(text(glue), /\bworkbench\("|from "workbench"|\.edge\(|workbench-dialect-spike/);
  for (const files of [glue, dialect]) {
    const all = text(files);
    // nothing of either reference solution: its name is the task's, its lines are not
    for (const form of FORMS) for (const line of reference(form).split("\n").map((l) => l.trim()).filter((l) => /\.(wire|edge|frame|stack|tabs|split|show|step|param)\(/.test(l))) assert.ok(!all.includes(line), `a leg holds the reference's line: ${line}`);
    assert.doesNotMatch(all, /fixtures\/reference|workbench-dialect-spike|kit\/compose\/[a-z-]+\.js\b(?!\))/);
    assert.equal(Object.keys(files).filter((f) => /workbench\.js$/.test(f)).length, 0);
  }
  // check.sh is the one file that names the repository: the checker has to be run from somewhere. A leg is told not to
  // open a file outside its folder, and record.js lists every outside path its transcript touched (metrics.json's `outside`)
  assert.match(glue["check.sh"], /exec node \S+\/scripts\/workbench-trial\/check\.js --form glue /);
});

test("the task, the rules and the brief are one text for both forms, and hold no line of code", async () => {
  const glue = (await legFiles("glue")).files, dialect = (await legFiles("dialect")).files;
  for (const f of ["task.md", "rules.md", ...PACKAGES.map((n) => `docs/packages/${n}.md`)]) assert.equal(glue[f], dialect[f], f);
  // the Seams section differs in two places only: its bullet that teaches the glue, and one mention of kit/compose
  const a = glue["docs/kit/API-seams.md"].split("\n"), b = dialect["docs/kit/API-seams.md"].split("\n");
  assert.equal(a.length, b.length);
  assert.equal(a.filter((l, i) => l !== b[i]).length, 2);
  assert.equal(dialect["docs/kit/API-seams.md"], seamsForDialect());
  const brief = read("../brief.md").split("\n---\n")[1];
  for (const t of [glue["task.md"], glue["rules.md"], brief]) assert.doesNotMatch(t, /compose\(|kit\/|"workbench"|\.wire|\.part|\.edge|\.frame|\.clock|\.show|split\(|stack\(|tabs\(|\bglue\b|Dialect|dialect/);
  for (const s of REPORT_SECTIONS) assert.ok(glue["rules.md"].includes(`**${s}**`), s);
  for (const n of ["lead", "pad", "bass", "seq", "mix", "fm-trio", "1200", "600", "150", "0.9", "0.6", "0.8", "0.5"]) assert.ok(glue["task.md"].includes(n), n);
  // each form's index names exactly the modules its checker allows
  for (const form of FORMS) for (const m of MODULES[form]) assert.ok((form === "glue" ? glue : dialect)["docs/README.md"].includes(`\`"${m}"\``), m);
  assert.ok(existsSync(here("../run.sh")) && (statSync(here("../run.sh")).mode & 0o111) !== 0);
  assert.match(read("../run.sh"), /node "\$WT\/setup\.js" "\$DIR" "\$FORM"/);
});

test("the documents made from the kit's are current", async () => {
  // the semantics page is semantics.js's output for today's kit/compose README: rerun it when the README changes
  assert.equal(read("../docs/dialect/semantics.md"), semantics(), "run: node scripts/workbench-trial/semantics.js > scripts/workbench-trial/docs/dialect/semantics.md");
  const page = semantics();
  for (const h of ["## Wire options", "## Invariants", "## The clock source", "## What a view may play", "## Printing", "## Codes", "## Layout", "## An anchored edge", "### The form"]) assert.ok(page.includes(`\n${h}\n`), h);
  for (const c of DROPPED_CODES) assert.ok(!page.includes(`| ${c} |`), c);
  for (const c of ["S111", "S112", "S116", "S122", "S123", "S202", "S205", "S251", "S256", "S257"]) assert.ok(page.includes(`| ${c} |`), c);
  // the Seams section is the kit's own, uncut
  const seams = seamsSection();
  assert.ok(seams.startsWith("## Seams: ports, frames and inputs\n") && !seams.slice(3).includes("\n## "));
  assert.ok(read("../../../kit/API.md").includes(seams.trimEnd()));
  const refs = await packageReferences();
  assert.deepEqual(Object.keys(refs), [...PACKAGES]);
  assert.match(refs.voice, /^# voice 0\.2\.0\n[\s\S]*- `note`: `Event<\{ pitch: f64, level: f64 \}>`[\s\S]*- `face`: 2 dims, with an extent/);
  assert.match(refs.keys, /- `played`: `Event<\{ key: f64, velocity: f64 \}>`[^\n]*at most 1 record per step/);
  assert.equal((await documents("dialect"))["workbench/reference.md"], read("../docs/dialect/reference.md"));
});

test("the workbench reference names every verb, handle side and code of its own that the surface has", () => {
  const ref = read("../docs/dialect/reference.md");
  for (const v of [".part(", ".clock(", ".wire(", ".edge(", ".stack(", ".tabs(", ".split(", ".show("]) assert.ok(ref.includes(`- \`${v}`), v);
  for (const s of ["out", "in", "param", "frame", "view"]) assert.ok(ref.includes(`\`<part>.${s}.<`), s);
  for (const c of ["G101", "G103", "G105", "G106", "G107", "G108", "G109", "G300", "G301", "G305"]) assert.ok(ref.includes(`| ${c} |`), c);
  // no worked example: every snippet is placeholders
  assert.doesNotMatch(ref, /\b(lead|pad|bass|seq|fm-trio)\b|\b(voice|mixer|keys)\(/);
  assert.ok(Object.keys(CODES).every((c) => /^T3\d\d$/.test(c)));
});
