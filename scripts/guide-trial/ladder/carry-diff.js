// The carry-forward diff (design section 2, item 2): what a leg did with a package it was handed. Each carried
// package is E (extended without an edit: something new imports it unchanged), P (patched in place), F (forked:
// copied under a new name and changed), S (stuck: unused, and the report says the leg could not) or U (unused).
// Usage: node carry-diff.js manifest <leg> <carried.json> <source package folder> ...   (setup.sh; copies the originals to <leg>.run/carried/)
//        node carry-diff.js <leg> [--json]                                              (after the run)
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, join, relative } from "node:path";
import { createHash } from "node:crypto";
import { isMain } from "./common.js";

/** @typedef {"E" | "P" | "F" | "S" | "U"} CarryClass */

/** Every file under a folder, as relative paths, sorted. @param {string} root @param {string} [dir] @returns {string[]} */
export function filesUnder(root, dir = root) {
  const out = [];
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) out.push(...filesUnder(root, p));
    else out.push(relative(root, p));
  }
  return out.sort();
}

/** @param {string} path */
const sha = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");

/** @param {string} root @returns {Record<string, string>} */
export function hashes(root) {
  return Object.fromEntries(filesUnder(root).map((f) => [f, sha(join(root, f))]));
}

/** Lines added plus lines removed between two texts, by `diff -U0`. @param {string} a @param {string} b */
export function changedLines(a, b) {
  const r = spawnSync("diff", ["-U0", a, b], { encoding: "utf8" });
  return r.stdout.split("\n").filter((l) => /^[+-]/.test(l) && !/^(\+\+\+|---)/.test(l)).length;
}

/** The set of non-blank lines of a package's .bench text. @param {string} root */
function lineSet(root) {
  const s = new Set();
  for (const f of filesUnder(root)) if (f.endsWith(".bench")) for (const l of readFileSync(join(root, f), "utf8").split("\n")) if (l.trim() !== "") s.add(l.trim());
  return s;
}

/** @param {string} leg @param {string} out @param {string[]} sources */
export function writeManifest(leg, out, sources) {
  const run = `${leg}.run`;
  const pkgs = join(leg, "packages");
  /** @type {Record<string, { source: string, files: Record<string, string> }>} */
  const manifest = {};
  for (const name of readdirSync(pkgs)) {
    const dir = join(pkgs, name);
    if (!statSync(dir).isDirectory()) continue;
    manifest[name] = { source: sources.find((s) => basename(s) === name) ?? "", files: hashes(dir) };
    rmSync(join(run, "carried", name), { recursive: true, force: true });
    cpSync(dir, join(run, "carried", name), { recursive: true });
  }
  writeFileSync(out, `${JSON.stringify(manifest, null, 2)}\n`);
}

const STUCK = /\b(stuck|could not|couldn't|cannot|can't|unable to|gave up|did not manage|failed to)\b/i;

/**
 * @param {string} leg
 * @returns {{ name: string, cls: CarryClass, changedLines: number, changedFiles: string[], forkedAs: string | null, importedBy: string[], note: string }[]}
 */
export function classify(leg) {
  const run = `${leg}.run`;
  const manifest = /** @type {Record<string, { files: Record<string, string> }>} */ (JSON.parse(readFileSync(join(run, "carried.json"), "utf8")));
  const pkgs = join(leg, "packages");
  const here = existsSync(pkgs) ? readdirSync(pkgs).filter((n) => statSync(join(pkgs, n)).isDirectory()) : [];
  const report = existsSync(join(leg, "REPORT.md")) ? readFileSync(join(leg, "REPORT.md"), "utf8") : "";
  // Every .bench the leg holds, outside wb/, bin/ and .claude/, by path relative to the leg.
  const benches = filesUnder(leg)
    .filter((f) => f.endsWith(".bench") && !/^(wb|bin|\.wb-bin|\.claude)\//.test(f))
    .map((f) => ({ f, text: readFileSync(join(leg, f), "utf8") }));
  /** @param {string} name @param {string} own */
  const importers = (name, own) => benches.filter((b) => !b.f.startsWith(`packages/${own}/`) && new RegExp(`^\\s*use\\s+${name}\\b`, "m").test(b.text)).map((b) => b.f);

  return Object.entries(manifest).map(([name, m]) => {
    const orig = join(run, "carried", name);
    const now = join(pkgs, name);
    /** @type {string[]} */
    let changedFiles = [];
    let lines = 0;
    if (existsSync(now)) {
      const cur = hashes(now);
      changedFiles = [...new Set([...Object.keys(m.files), ...Object.keys(cur)])].filter((f) => m.files[f] !== cur[f]);
      for (const f of changedFiles) lines += changedLines(existsSync(join(orig, f)) ? join(orig, f) : "/dev/null", existsSync(join(now, f)) ? join(now, f) : "/dev/null");
    }
    const importedBy = existsSync(now) ? importers(name, name) : [];
    // A fork: a package the leg added that holds at least half the original's lines.
    const origLines = lineSet(orig);
    let forkedAs = null;
    let forkLines = 0;
    for (const other of here.filter((n) => !(n in manifest))) {
      const theirs = lineSet(join(pkgs, other));
      const shared = [...origLines].filter((l) => theirs.has(l)).length;
      if (origLines.size > 0 && shared / origLines.size >= 0.5) {
        forkedAs = other;
        forkLines = origLines.size - shared + [...theirs].filter((l) => !origLines.has(l)).length;
        break;
      }
    }
    /** @type {CarryClass} */
    let cls;
    let note = "";
    if (existsSync(now) && changedFiles.length > 0) {
      cls = "P";
      note = `${lines} line(s) changed in ${changedFiles.join(", ")}`;
    } else if (existsSync(now) && importedBy.length > 0) {
      cls = "E";
      note = `imported unchanged by ${importedBy.join(", ")}`;
    } else if (forkedAs !== null) {
      cls = "F";
      lines = forkLines;
      note = `copied as packages/${forkedAs} (${forkLines} line(s) differ)`;
    } else if (report.split("\n").some((l) => l.includes(name) && STUCK.test(l))) {
      cls = "S";
      note = "unused, and the report says the leg could not";
    } else {
      cls = "U";
      note = existsSync(now) ? "unchanged and imported by nothing" : "removed, and no fork found";
    }
    return { name, cls, changedLines: lines, changedFiles, forkedAs, importedBy, note };
  });
}

/** The K006 findings (a stale package hash) a transcript mentions. @param {string} leg */
export function k006(leg) {
  const t = `${leg}.run/transcript.jsonl`;
  return existsSync(t) ? (readFileSync(t, "utf8").match(/K006/g) ?? []).length : 0;
}

const [cmd, ...rest] = isMain(import.meta.url) ? process.argv.slice(2) : [];
if (cmd === "manifest") {
  const [leg, out, ...sources] = rest;
  writeManifest(leg, out, sources);
} else if (cmd !== undefined) {
  const rows = classify(cmd);
  const k = k006(cmd);
  if (rest.includes("--json")) console.log(JSON.stringify({ packages: rows, k006: k }, null, 2));
  else {
    for (const r of rows) console.log(`${r.cls}  ${r.name}: ${r.note}`);
    console.log(`K006 findings in the transcript: ${k}`);
  }
}
