// The folder run.sh gives a leg: task.md, rules.md, check.sh, hash.sh and the kit's documentation, and nothing else.
// The document list is held to the links of kit/START.md and kit/API.md; no worked view, no reference solution and no
// examples folder reaches a leg, and neither do the task, the rules or the brief teach how.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { REPORT_SECTIONS } from "../checker/leg.js";

const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const REPO = here("../../..");
const RUN = here("../run.sh");
const env = { ...process.env, LENS_SETUP_ONLY: "1" };

/** A leg folder set up by run.sh with no agent started; `use` gets its path. @param {(dir: string) => void} use */
function setUp(use) {
  const base = mkdtempSync(join(tmpdir(), "roll-trial-run-"));
  const dir = join(base, "leg");
  try {
    const out = execFileSync("sh", [RUN, dir, "none"], { env, encoding: "utf8" });
    assert.match(out, /leg\n$/);
    assert.ok(!existsSync(join(dir, "transcript.jsonl")), "no agent was started");
    use(dir);
  } finally { rmSync(base, { recursive: true, force: true }); }
}
/** Every file under a folder, by its path from it. @param {string} dir @returns {string[]} */
const filesUnder = (dir) => /** @type {string[]} */ (readdirSync(dir, { recursive: true })).filter((f) => statSync(join(dir, f)).isFile());
/** The relative links of a Markdown text, without their anchors (a `<placeholder>` is no link). @param {string} text */
const linksOf = (text) => [...text.matchAll(/\]\(([^)#\s]+)(?:#[^)]*)?\)/g)].map((m) => m[1]).filter((l) => !/^[a-z]+:|^</.test(l));

test("a leg's folder holds the task, the rules, a check.sh that runs the checker, hash.sh and the docs, and nothing else", () => {
  setUp((dir) => {
    assert.deepEqual(readdirSync(dir).sort(), ["check.sh", "docs", "hash.sh", "rules.md", "task.md"]);
    for (const f of ["task.md", "rules.md"]) assert.equal(readFileSync(join(dir, f), "utf8"), readFileSync(here(`../${f}`), "utf8"));
    const check = spawnSync("sh", [join(dir, "check.sh")], { encoding: "utf8" });
    assert.equal(check.status, 1, check.stdout + check.stderr);
    assert.match(check.stdout, /T100/);
    assert.ok(JSON.parse(readFileSync(join(dir, "log.jsonl"), "utf8").trim()).codes.includes("T100"));
  });
});

test("every page kit/START.md and kit/API.md link is in the leg's docs, as the kit has it", () => {
  setUp((dir) => {
    let n = 0;
    for (const from of ["START.md", "API.md"]) {
      for (const l of linksOf(readFileSync(join(REPO, "kit", from), "utf8"))) {
        const copy = resolve(join(dir, "docs/kit"), l);
        assert.ok(existsSync(copy), `${l}, which kit/${from} links`);
        if (statSync(copy).isFile()) assert.equal(readFileSync(copy, "utf8"), readFileSync(resolve(REPO, "kit", l), "utf8"), l);
        n++;
      }
    }
    assert.ok(n > 15, `${n} links`);
    for (const f of readdirSync(join(REPO, "kit/docs"))) assert.ok(existsSync(join(dir, "docs/kit/docs", f)), f);
    // kit/define's README sends a view's author on to the host's page for the snapshot and the events
    assert.ok(existsSync(join(dir, "docs/kit/page/host/README.md")));
  });
});

test("a leg is handed no worked view, no examples folder, no reference solution and no kit code", () => {
  const roots = [join(REPO, "examples"), here("../fixtures"), join(REPO, "scripts/lens-trial/fixtures")];
  const texts = new Set(roots.flatMap((r) => filesUnder(r).filter((f) => f.endsWith(".js")).map((f) => readFileSync(join(r, f), "utf8"))));
  assert.ok(texts.size > 30);
  setUp((dir) => {
    for (const f of filesUnder(dir)) {
      const text = readFileSync(join(dir, f), "utf8");
      assert.ok(!texts.has(text), `${f} is a copy of a worked package's file`);
      for (const mark of ["rollDialect", "roll-grid", "pianoroll", "pins-board", "optic-section", "dots-field"]) assert.ok(!text.includes(mark), `${f} holds ${mark}`);
      if (f.startsWith("docs/") && f.endsWith(".js")) assert.equal(f, "docs/kit/define/codes.js");
    }
    assert.ok(!existsSync(join(dir, "examples")) && !existsSync(join(dir, "docs/examples")) && !existsSync(join(dir, "fixtures")));
    // the repository is named only by the two tools, which must run it
    for (const f of ["task.md", "rules.md"]) assert.ok(!readFileSync(join(dir, f), "utf8").includes(REPO), f);
  });
});

test("the task, the rules and the brief state what, not how, and never name the retired picture path", () => {
  const task = readFileSync(here("../task.md"), "utf8"), rules = readFileSync(here("../rules.md"), "utf8"), brief = readFileSync(here("../brief.md"), "utf8");
  const sent = brief.slice(brief.indexOf("\n---\n"));
  for (const [name, text] of Object.entries({ task, rules, brief: sent })) {
    assert.doesNotMatch(text, /\bDraw\b|\b[Ll]ayers?\b|\b[Ss]tage\b|\bplace\b|T12\d/, `${name} names the retired path`);
    assert.doesNotMatch(text, /defineUI|defineDialect|defineRuntime|defineGrammar|\.wire\(|\.part\(|views:|snapshot|wb-(?!package)|customElements|render\(|render:|\bGrip\b|\bControl\b/, `${name} says how`);
  }
  for (const what of [/beats by pitches|pitches by beats|grid/i, /click/i, /handle/i, /playhead/i, /scroll/i]) assert.match(task, what);
  for (const s of REPORT_SECTIONS) assert.ok(rules.includes(`**${s}**`), s);
  assert.match(brief, /rules\.md/);
});

test("run.sh refuses a wrong argument count, opus, an existing folder, a relative path and a folder in the repository", () => {
  const base = mkdtempSync(join(tmpdir(), "roll-trial-run-"));
  try {
    for (const args of [[join(base, "a")], [join(base, "a"), "none", "x"], [join(base, "a"), "opus"], [join(base, "a"), "claude-opus-5"], [base, "none"], ["leg", "none"], [join(REPO, "scripts/roll-trial/x"), "none"], [`${base}/b/../c`, "none"]]) {
      assert.equal(spawnSync("sh", [RUN, ...args], { env }).status, 2, args.join(" "));
    }
    assert.ok(!existsSync(join(base, "a")));
    assert.ok(!existsSync(join(REPO, "scripts/roll-trial/x")));
  } finally { rmSync(base, { recursive: true, force: true }); }
});
