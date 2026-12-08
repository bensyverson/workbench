// The book trial's checker: the mechanical rules 1 to 6 of the design's dogfood plan, over `<root>/book/*.md`
// against the workbench sources in <root>. A throwaway-grade stand-in for `wb check`'s book stage.
// CLI: node book-check.mjs <root> [--full]     (check-book.sh wraps it)
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, basename, dirname } from "node:path";
import { spawnSync } from "node:child_process";
import { pathToFileURL } from "node:url";
import { parseLink, extractLinks, extractFences } from "./links.mjs";
import { scanWorkbench } from "./sources.mjs";
import { resolveLink, workbenchFile, countOf, slug } from "./resolve.mjs";

/**
 * @typedef {{ n: number, title: string, status: "PASS" | "FAIL" | "NA", lines: string[], summary: string }} RuleResult
 * @typedef {{ rules: RuleResult[], notes: string[], passed: number, total: number }} Report
 * @typedef {(file: string) => { ok: boolean, out: string }} RunCheck
 * @typedef {{ stem: string, name: string, text: string, headings: string[] }} Page
 */

const MAX_WORDS = 400;

/** @param {string} root @returns {Page[]} quick-start first, then the rest by file name */
function readPages(root) {
  const dir = join(root, "book");
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => f.endsWith(".md"))
    .sort((a, b) => (a === "quick-start.md" ? -1 : b === "quick-start.md" ? 1 : a.localeCompare(b)))
    .map((name) => {
      const text = readFileSync(join(dir, name), "utf8");
      const headings = [...text.matchAll(/^#{1,6}\s+(.+?)\s*#*$/gm)].map((m) => slug(m[1]));
      return { stem: basename(name, ".md"), name, text, headings };
    });
}

/** The first paragraph after the title: a plain line, not a heading, list or fence.
 * @param {string[]} lines the lines after the title */
function firstParagraph(lines) {
  for (const l of lines) {
    if (l.trim() === "") continue;
    return /^\s*(#|[-*+]\s|\d+[.)]\s|```|~~~|>)/.test(l) ? undefined : l.trim();
  }
  return undefined;
}

/** @param {string} text */
function words(text) {
  const prose = text.split(/^\s*(?:```|~~~).*$/m).filter((_, i) => i % 2 === 0).join(" ");
  return prose.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").split(/\s+/).filter(Boolean).length;
}

/** Numbered steps: a line `N. ...` and what follows until the next step, a heading, or a blank line not followed by an indent.
 * @param {string[]} lines @returns {{ n: number, text: string }[]} */
function steps(lines) {
  /** @type {{ n: number, text: string }[]} */
  const out = [];
  let open = false;
  lines.forEach((l, i) => {
    if (/^ {0,3}\d+[.)]\s/.test(l)) {
      out.push({ n: out.length + 1, text: l });
      open = true;
    } else if (open && /^#/.test(l)) open = false;
    else if (open && l.trim() === "") open = /^\s{2,}\S/.test(lines[i + 1] ?? "");
    else if (open) out[out.length - 1].text += "\n" + l;
  });
  return out;
}

/** @param {Page | undefined} qs @returns {{ fails: string[], summary: string, notes: string[] }} */
function ruleOne(qs) {
  if (!qs) return { fails: ["book/quick-start.md does not exist"], summary: "", notes: [] };
  const fails = [];
  const notes = [];
  const lines = qs.text.split("\n");
  const first = lines.findIndex((l) => l.trim() !== "");
  if (first < 0 || !/^# \S/.test(lines[first])) fails.push("quick-start.md does not start with a `# ` heading");
  if (first >= 0 && firstParagraph(lines.slice(first + 1)) === undefined) fails.push("no paragraph between the title and the steps");
  const st = steps(lines);
  if (st.length < 3 || st.length > 7) fails.push(`${st.length} numbered steps; wants 3 to 7`);
  for (const s of st) if (!/\]\(wb:/.test(s.text)) fails.push(`step ${s.n} has no wb: link`);
  const w = words(qs.text);
  if (w > MAX_WORDS) notes.push(`quick-start.md is ${w} words (about ${MAX_WORDS} at most; a note, not a fail)`);
  return { fails, summary: `${st.length} steps, ${w} words`, notes };
}

/** A fresh copy of the workbench's files for applying an edit or checking a fence, made inside the leg's own
 * folder (a leg's sandbox writes nowhere else), under a dot name the scan skips.
 * @param {import("./sources.mjs").Workbench} wb */
function copyWorkbench(wb) {
  const dir = mkdtempSync(join(wb.root, ".book-tmp-"));
  for (const rel of wb.files) {
    mkdirSync(dirname(join(dir, rel)), { recursive: true });
    copyFileSync(join(wb.root, rel), join(dir, rel));
  }
  return dir;
}

/** `wb check` for a file that composes a Workbench, `wb bench check` otherwise (as guide-trial's check.sh chooses).
 * @param {string} wbCmd @returns {RunCheck} */
export function wbCheck(wbCmd) {
  return (file) => {
    const composes = /\bWorkbench\(\)/.test(readFileSync(file, "utf8"));
    const r = spawnSync(wbCmd, composes ? ["check", file] : ["bench", "check", file], { encoding: "utf8" });
    const out = `${r.stdout ?? ""}${r.stderr ?? ""}`.replace(/\s+/g, " ").trim();
    return { ok: r.status === 0, out: r.error ? String(r.error) : out };
  };
}

/** @param {string} out */
const brief = (out) => out.replace(/\/\S*\//g, "").slice(0, 200);

/**
 * Runs the rules over a leg's folder.
 * @param {string} root
 * @param {{ runCheck: RunCheck, full?: boolean }} opts `full`: the task asks for chapters, so rule 6 applies
 * @returns {Report}
 */
export function checkBook(root, opts) {
  const pages = readPages(root);
  const wb = scanWorkbench(root);
  const at = (/** @type {Page} */ p, /** @type {number} */ line) => `book/${p.name}:${line}`;
  /** @type {string[]} */
  const notes = [];
  /** @type {RuleResult[]} */
  const rules = [1, 2, 3, 4, 5, 6].map((n) => ({ n, title: "", status: "PASS", lines: [], summary: "" }));
  const [r1, r2, r3, r4, r5, r6] = rules;

  const one = ruleOne(pages.find((p) => p.stem === "quick-start"));
  r1.lines.push(...one.fails);
  r1.summary = `quick-start.md shape (${one.summary})`;
  notes.push(...one.notes);

  /** @type {{ page: Page, line: number, link: ReturnType<typeof parseLink> }[]} */
  const wbLinks = [];
  for (const p of pages) {
    for (const l of extractLinks(p.text)) {
      const where = at(p, l.line);
      if (l.unclosed) r2.lines.push(`${where} ${l.target.slice(0, 80)}: an unbalanced ( makes this no link in Markdown; percent-encode parentheses in a value as %28 and %29`);
      else if (l.target.startsWith("<"))r2.lines.push(`${where} ${l.target}: angle brackets are not the link spelling; write [text](wb:verb?name=value)`);
      else if (l.spaces) r2.lines.push(`${where} ${l.target}: a space in a link target; write %20`);
      else if (l.target.startsWith("wb:")) {
        const link = parseLink(l.target);
        for (const e of link.errors) r2.lines.push(`${where} ${l.target}: ${e}`);
        if (!link.errors.length) wbLinks.push({ page: p, line: l.line, link });
      } else if (!l.target.startsWith("https:")) notes.push(`${where} link ${l.target} is neither wb: nor https: (shown as text)`);
    }
  }
  r2.summary = `${wbLinks.length} wb: links parse`;

  /** @type {string[]} */
  const byHand = [];
  const pageInfo = pages.map((p) => ({ stem: p.stem, headings: p.headings }));
  for (const { page, line, link } of wbLinks) {
    const res = resolveLink(link, wb, pageInfo);
    for (const e of res.errors) r3.lines.push(`${at(page, line)} wb:${link.verb}: ${e}`);
    if (res.byHand) byHand.push(`${link.args.path}=${link.args.value}`);
  }
  r3.summary = "names resolve";
  if (byHand.length) notes.push(`${byHand.length} set?path link(s) are checked by hand: ${byHand.join("; ")}`);

  const edits = wbLinks.filter((l) => l.link.verb === "edit");
  const fences = pages.flatMap((p) => extractFences(p.text).filter((f) => f.lang === "bench").map((f) => ({ page: p, fence: f })));
  /** @type {string | undefined} */
  let baseline;
  const baselineOk = () => {
    baseline ??= wb.entries.every((e) => opts.runCheck(join(root, e)).ok) ? "ok" : "broken";
    return baseline === "ok";
  };
  for (const { page, line, link } of edits) {
    const where = at(page, line);
    const f = workbenchFile(wb, link.args.file);
    if ("error" in f) {
      r4.lines.push(`${where} edit: ${f.error}`);
      continue;
    }
    const text = readFileSync(f.path, "utf8");
    const n = countOf(text, link.args.find);
    if (n !== 1) {
      r4.lines.push(`${where} edit: find text ${n === 0 ? "not found" : `occurs ${n} times`} in ${link.args.file}`);
      continue;
    }
    const dir = copyWorkbench(wb);
    try {
      writeFileSync(join(dir, link.args.file), text.replace(link.args.find, () => link.args.with));
      const bad = wb.entries.map((e) => ({ e, r: opts.runCheck(join(dir, e)) })).find((x) => !x.r.ok);
      if (bad) r4.lines.push(`${where} edit: the edited text does not check${baselineOk() ? "" : " (the unedited workbench does not check either)"}: ${bad.e}: ${brief(bad.r.out)}`);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
  r4.summary = `${edits.length} edit link(s) apply and check`;

  /** @type {string | undefined} */
  let fenceDir;
  for (const { page, fence } of fences) {
    const where = `book/${page.name}: fence at line ${fence.line}`;
    if (fence.file !== undefined) {
      const f = workbenchFile(wb, fence.file);
      if ("error" in f) {
        r5.lines.push(`${where}: ${f.error}`);
        continue;
      }
      const have = readFileSync(f.path, "utf8").split("\n").map((l) => l.trim());
      let pos = 0;
      const want = fence.body.split("\n").map((l) => l.trim()).filter(Boolean);
      for (const [i, l] of want.entries()) {
        const j = have.indexOf(l, pos);
        if (j < 0) {
          r5.lines.push(`${where}: line ${i + 1} "${l.slice(0, 60)}" not found in ${fence.file}${pos ? " after the previous line" : ""}`);
          break;
        }
        pos = j + 1;
      }
    } else {
      fenceDir ??= copyWorkbench(wb);
      const file = join(fenceDir, "__fence.bench");
      writeFileSync(file, fence.body);
      const r = opts.runCheck(file);
      if (!r.ok) r5.lines.push(`${where} does not check: ${brief(r.out)}`);
    }
  }
  if (fenceDir) rmSync(fenceDir, { recursive: true, force: true });
  r5.summary = `${fences.length} bench fence(s)`;

  const chapters = pages.filter((p) => p.stem !== "quick-start" && p.stem !== "contents");
  if (opts.full || chapters.length) {
    const contents = pages.find((p) => p.stem === "contents");
    if (!contents && opts.full) r6.lines.push("book/contents.md is missing: the contents list of the whole book");
    if (!chapters.length) r6.lines.push("no chapter pages (book/<NN>-<slug>.md)");
    for (const p of chapters) {
      const lines = p.text.split("\n");
      const t = lines.findIndex((l) => l.trim() !== "");
      const title = /^# (\S.*)$/.exec(lines[t] ?? "")?.[1].trim();
      if (!title) r6.lines.push(`${p.name}: no title (a # heading first)`);
      if (title && firstParagraph(lines.slice(t + 1)) === undefined) r6.lines.push(`${p.name}: no summary paragraph after the title`);
      const live = extractLinks(p.text).filter((l) => l.target.startsWith("wb:")).length;
      if (live < 3) r6.lines.push(`${p.name}: needs at least 3 live links (has ${live})`);
      const kp = lines.findIndex((l) => /^#{2,3}\s+key points\b/i.test(l));
      const after = kp < 0 ? [] : lines.slice(kp + 1);
      const next = after.findIndex((l) => /^#/.test(l));
      if (kp < 0 || !(next < 0 ? after : after.slice(0, next)).some((l) => /^\s*[-*+]\s+\S/.test(l))) r6.lines.push(`${p.name}: no key points list`);
      if (contents && title && !contents.text.toLowerCase().includes(title.toLowerCase()) && !contents.text.includes(`page=${p.stem}`)) {
        r6.lines.push(`contents.md does not name chapter "${title}" (${p.name})`);
      }
    }
    r6.summary = `${chapters.length} chapter(s) and the contents`;
    if (chapters.length < 2) notes.push(`${chapters.length} chapter page(s) written`);
  } else {
    r6.status = "NA";
    r6.summary = "not applicable (no chapters asked for)";
  }

  rules.forEach((r, i) => {
    r.title = ["quick-start shape", "link syntax", "names resolve", "edits apply and check", "bench fences", "chapters and contents"][i];
    if (r.status !== "NA") r.status = r.lines.length ? "FAIL" : "PASS";
  });
  const counted = rules.filter((r) => r.status !== "NA");
  return { rules, notes, passed: counted.filter((r) => r.status === "PASS").length, total: counted.length };
}

/** @param {Report} r @returns {string[]} the lines check-book.sh prints */
export function format(r) {
  const out = [];
  for (const rule of r.rules) {
    if (rule.status === "FAIL") for (const l of rule.lines) out.push(`FAIL rule ${rule.n}: ${l}`);
    else out.push(`${rule.status} rule ${rule.n}: ${rule.summary || rule.title}`);
  }
  for (const n of r.notes) out.push(`NOTE ${n}`);
  out.push(`RESULT: ${r.passed}/${r.total} rules passed (mechanical only: names are read from the text, so a pass is a floor; read the book as a reader)`);
  return out;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  const root = args.find((a) => !a.startsWith("--"));
  if (!root) {
    console.error("usage: node book-check.mjs <root> [--full]");
    process.exit(2);
  }
  const full = args.includes("--full") || existsSync(join(root, ".book-full"));
  const report = checkBook(root, { runCheck: wbCheck(process.env.WB_CMD || "wb"), full });
  console.log(format(report).join("\n"));
  process.exit(report.passed === report.total ? 0 : 1);
}
