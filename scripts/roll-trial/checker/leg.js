// The roll trial's leg check. The leg folder holds one package folder, `workbench.js` (the glue) and REPORT.md. The
// checks are the kit's own: the package loads as the workbench page loads it, its examples build and its tests pass;
// each example, played alone as a page preset, and then the glue load with a clean render check and a clean run; the
// kit's generated fuzzer, seeded, finds nothing in either. The hand-in declares nothing of the retired picture path
// (retired.js). The T1xx codes are the trial's own; every other code is the kit's or the host's.
//
// The checker's page and its frames are the Lens Bench trial's (checker/env.js); the glue is loaded as the workbench
// trial loads one (loadForm). Nothing here judges what the piano roll does: that is read in a browser.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { readPackageDir, PackageDirError } from "../../pkg/dir.js";
import { checkExamples, textOf } from "../../../kit/package/index.js";
import { runTests } from "../../../kit/page/index.js";
import { moduleScope } from "../../../kit/define/index.js";
import { loadOnePackage, loadPreset } from "../../../kit/page/host/load.js";
import { placedViews } from "../../../kit/page/host/view-feed.js";
import { loadRenders } from "../../../kit/page/host/view-check.js";
import { fuzzWorkbench, formatFailure, interactionKinds } from "../../../kit/page/host/view-fuzz.js";
import { ENV, drivenSession } from "../../lens-trial/checker/env.js";
import { loadForm } from "../../workbench-trial/checker/leg.js";
import { retiredIn } from "./retired.js";

/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix: string, file: string, line: number }} Diagnostic */
/** @typedef {{ ok: boolean, diagnostics: Diagnostic[], notes: string[], measured: Record<string, unknown> }} CheckResult */

/** The leg folder is missing. */
export class CheckTargetError extends Error {}

/** The fuzzer's run of each example and of the glue: the same on every check, so a failure repeats. */
export const FUZZ = Object.freeze({ seed: 1, steps: 120 });
/** How long each is played before its run's diagnostics are read, in frames of 1/60 s. */
const PLAY_FRAMES = 120;
/** The sections REPORT.md holds (rules.md, R5), in order. */
export const REPORT_SECTIONS = Object.freeze(["Difficulty", "What I built", "The view", "Where the docs misled me", "What I guessed", "What I fought", "Gaps", "Docs I could not reach", "Checker runs"]);

/** @param {string} code @param {string} message @param {string} fix @param {string} [file] @param {number} [line] @returns {Diagnostic} */
const t = (code, message, fix, file = "wb-package.json", line = 1) => ({ code, severity: "error", message, fix, file, line });

/** The folder of the package a host diagnostic is about (the loader's source `package <label>`), as a prefix; none otherwise. @param {any} d */
const packagePrefix = (d) => (typeof d.source === "string" && d.source.startsWith("package ") ? `${d.source.slice("package ".length)}/` : "");

/** A host diagnostic as the checker prints it: its own file under `prefix`, else `file`. @param {any} d @param {string} file @param {string} [prefix] @returns {Diagnostic} */
const fromHost = (d, file, prefix = packagePrefix(d)) => ({ code: d.code, severity: d.severity === "warning" ? "warning" : "error", message: d.message, fix: d.fix ?? "see the code's documentation", file: typeof d.file === "string" && d.file && !d.file.startsWith("data:") ? prefix + d.file : file, line: d.line ?? 1 });

/** The H and N diagnostics of a session's page and run. @param {any} pg @param {string} file */
const runDiagnostics = (pg, file) => [
  ...pg.diagnostics.map((/** @type {any} */ d) => fromHost({ ...d, fix: d.fix ?? "see kit/page's codes" }, file)),
  ...pg.run.diagnostics.map((/** @type {any} */ d) => fromHost({ ...d, message: `${d.part ? `${d.part}: ` : ""}${d.message} (at T=${d.T})`, fix: d.fix ?? "see kit/run's codes" }, file)),
];

/** T130: REPORT.md and its sections, as headings. @param {string} dir @returns {Diagnostic[]} */
function reportProblems(dir) {
  const path = join(dir, "REPORT.md");
  if (!existsSync(path)) return [t("T130", "there is no REPORT.md", "write it with the sections rules.md lists (R5)", "REPORT.md")];
  const headings = readFileSync(path, "utf8").split("\n").filter((l) => /^#{1,6}\s|^\s*(\d+\.\s+)?\*\*/.test(l)).join("\n").toLowerCase();
  const missing = REPORT_SECTIONS.filter((s) => !headings.includes(s.toLowerCase()));
  return missing.length ? [t("T130", `REPORT.md lacks the section${missing.length === 1 ? "" : "s"} ${missing.join(", ")}`, "give each section rules.md lists (R5) a heading of its name", "REPORT.md")] : [];
}

/** The code files of a leg's hand-in: workbench.js and every .js file of its package folders. @param {string} dir @param {string[]} folders */
function handIn(dir, folders) {
  const out = existsSync(join(dir, "workbench.js")) ? [{ path: "workbench.js", glue: true }] : [];
  for (const f of folders) {
    for (const p of /** @type {string[]} */ (readdirSync(join(dir, f), { recursive: true }))) if (/\.m?js$/.test(p)) out.push({ path: `${f}/${p}`, glue: false });
  }
  return out;
}

/** @param {string} dir */
const packageFolders = (dir) => readdirSync(dir, { withFileTypes: true })
  .filter((e) => e.isDirectory() && !e.name.startsWith(".") && existsSync(join(dir, e.name, "wb-package.json")))
  .map((e) => e.name);

/** The entry the manifest names, for a message about it. @param {Record<string, string | Uint8Array>} files @param {string} which */
function manifestEntry(files, which) {
  try { return JSON.parse(textOf(files["wb-package.json"]) ?? "{}").entry?.[which] ?? "wb-package.json"; } catch { return "wb-package.json"; }
}

/**
 * A loaded preset or glue played, its run's diagnostics read, and the kit's fuzzer run on it (T118, with the seed and
 * the shortest prefix that reproduces; T105 when it has nothing to send).
 * @param {any} loaded @param {string} where  the file a problem is reported in @param {string} what  as the note names it @param {string[]} notes
 */
async function play(loaded, where, what, notes) {
  const { session, frames } = drivenSession(loaded);
  frames(PLAY_FRAMES);
  const out = runDiagnostics(session.page, where);
  session.stop();
  const { renders } = await loadRenders(loaded, ENV.importUrl);
  const kinds = interactionKinds(loaded);
  if (!kinds.sources.length) out.push(t("T105", `${what}: the fuzzer has nothing to send, so a person can do nothing the kit knows of${kinds.skipped.length ? ` (${kinds.skipped.join("; ")})` : ""}`, "declare what a person plays in your UI (docs/kit/API.md, defineUI), and in a glue wire it to the part", where));
  const r = fuzzWorkbench(loaded, { ...FUZZ, renders });
  if (r.failure) out.push(t("T118", `${what}: ${formatFailure(r)}`, "make the page hold for every interaction your declarations allow: guard what a view reads (an empty list, a value at its range's edge, text with < or & in it) and keep the step total", where));
  notes.push(`${what}: fuzzed ${r.interactions.length} interactions (seed ${FUZZ.seed}), ${r.checked.renders} renders checked; sends ${kinds.fuzzed.join(", ") || "nothing"}${r.skipped.length ? `; not fuzzed: ${r.skipped.join("; ")}` : ""}`);
  return { out, measured: { fuzz: { seed: FUZZ.seed, interactions: r.interactions.length, renders: r.checked.renders, sends: kinds.fuzzed, skipped: r.skipped, failure: r.failure ? { code: r.failure.code, message: r.failure.message, at: r.failure.at } : null } } };
}

/**
 * Checks a leg folder.
 * @param {string} dir
 * @returns {Promise<CheckResult>}
 */
export async function checkLeg(dir) {
  if (!existsSync(dir)) throw new CheckTargetError(`${dir} does not exist`);
  /** @type {Diagnostic[]} */
  const out = reportProblems(dir);
  /** @type {string[]} */
  const notes = [];
  /** @type {Record<string, unknown>} */
  const measured = {};
  const done = () => ({ ok: !out.some((d) => d.severity === "error"), diagnostics: out, notes, measured });
  const folders = packageFolders(dir);
  for (const f of handIn(dir, folders)) out.push(...retiredIn(f.path, readFileSync(join(dir, f.path), "utf8"), f).map((d) => t(d.code, d.message, d.fix, d.file, d.line)));
  if (folders.length !== 1) {
    out.push(t("T100", `the folder holds ${folders.length} package folders, not one`, "hand in exactly one package folder (with its wb-package.json) beside workbench.js", "."));
    if (!folders.length) return done();
  }
  const label = folders[0];
  const at = (/** @type {string} */ f) => `${label}/${f}`;
  let files;
  try { files = readPackageDir(join(dir, label)); } catch (e) { if (e instanceof PackageDirError) throw new CheckTargetError(e.message); throw e; }
  const { pkg, diagnostics } = await loadOnePackage(label, files, ENV);
  out.push(...diagnostics.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  if (!pkg) return done();
  const loaded = pkg.loaded;
  const options = {
    importModule: (/** @type {string} */ p) => ENV.importUrl(/** @type {string} */ (pkg.urls.get(p))),
    buildOptions: (/** @type {string} */ p, /** @type {any} */ mod) => moduleScope(textOf(files[p]) ?? "", mod),
  };
  const ex = await checkExamples(loaded, options);
  out.push(...ex.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  if (!ex.length && (loaded.tests ?? []).length) {
    const tr = await runTests(loaded, options);
    out.push(...tr.diagnostics.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
    measured.tests = { run: tr.results.length, passed: tr.results.filter((r) => r.ok).length };
  }
  const views = /** @type {Record<string, any>} */ (loaded.ui?.views ?? {});
  if (!Object.keys(views).length) out.push(t("T115", "the UI declares no view, so there is no picture to check", "declare your piano roll in your UI's views (docs/kit/API.md, \"Views\")", at(manifestEntry(files, "ui"))));
  for (const [name, v] of Object.entries(views)) {
    if (typeof v.render !== "string") notes.push(`the view '${name}' is a custom element: the kit does not run it, so neither the render check nor the fuzzer sees what it draws or sends`);
  }
  measured.views = Object.fromEntries(Object.entries(views).map(([n, v]) => [n, typeof v.render === "string" ? "render" : "element"]));
  const examples = loaded.examples ?? [];
  if (!examples.length) out.push(t("T101", "the manifest lists no example", "write an example Program and list it in \"examples\"", at("wb-package.json")));
  if (!ex.length) {
    const name = JSON.parse(textOf(files["wb-package.json"]) ?? "{}").name;
    for (const example of examples) {
      const where = at(example);
      const preset = await loadPreset({ packages: { [label]: files }, package: name, example }, ENV);
      out.push(...preset.diagnostics.map((d) => fromHost(d, where, `${label}/`)));
      if (!preset.composed) continue;
      const r = await play(preset, where, example, notes);
      out.push(...r.out);
      measured[example] = r.measured;
    }
  }
  const gluePath = join(dir, "workbench.js");
  if (!existsSync(gluePath)) {
    out.push(t("T111", "there is no workbench.js", "write the glue as workbench.js in your folder, beside the package", "workbench.js"));
    return done();
  }
  const w = await loadForm(readFileSync(gluePath, "utf8"), "glue", { [label]: files });
  out.push(...w.diagnostics);
  if (!w.loaded) {
    if (!out.some((d) => d.severity === "error")) out.push(t("T111", "the glue did not build", "see the diagnostics above", "workbench.js"));
    return done();
  }
  const dialect = w.loaded.packages[0]?.name;
  const parts = w.loaded.composed.parts.filter((/** @type {any} */ p) => p.dialect === dialect).map((/** @type {any} */ p) => /** @type {string} */ (p.name));
  if (!parts.length) out.push(t("T112", `no part of the glue is a ${dialect}`, "add a part of your package to the glue", "workbench.js"));
  const { session, frames } = drivenSession(w.loaded);
  frames(PLAY_FRAMES);
  const shown = placedViews(session.layout).filter((v) => parts.includes(v.part) && session.viewSnapshot(v.part, v.view)).map((v) => `${v.part}.${v.view}`);
  session.stop();
  if (parts.length && !shown.length) out.push(t("T113", "the glue shows no view of your package", "show your part, or its views in a layout (docs/kit/compose/README.md, \"Layout\")", "workbench.js"));
  const r = await play(w.loaded, "workbench.js", "workbench.js", notes);
  out.push(...r.out);
  measured.glue = { parts, shown, ...r.measured };
  return done();
}
