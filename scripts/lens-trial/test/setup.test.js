// The folder run.sh gives a leg, in each mode (leaf twJXv2): the original mode's folder is the 2026-11-29 run's (its
// task, its rules, its check.sh), and a view leg's has the view task and rules, a check.sh in view mode, and every
// page kit/API.md sends an author to for views. A view leg must not be handed a worked view: its folder holds no copy
// of the kit's view fixture (examples/views) or of the camera trial's frozen Lens view, and its task, rules and brief
// hold no line of kit code.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const REPO = here("../../..");
const RUN = here("../run.sh");
const env = { ...process.env, LENS_SETUP_ONLY: "1" };

/** A leg folder set up by run.sh with no agent started; `use` gets its path. @param {string[]} mode @param {(dir: string) => void} use */
function setUp(mode, use) {
  const base = mkdtempSync(join(tmpdir(), "lens-trial-run-"));
  const dir = join(base, "leg");
  try {
    const out = execFileSync("sh", [RUN, dir, "none", ...mode], { env, encoding: "utf8" });
    assert.match(out, /leg\n$/);
    assert.ok(!existsSync(join(dir, "transcript.jsonl")), "no agent was started");
    use(dir);
  } finally { rmSync(base, { recursive: true, force: true }); }
}
/** Every file under a folder, by its path from it. @param {string} dir @returns {string[]} */
const filesUnder = (dir) => /** @type {string[]} */ (readdirSync(dir, { recursive: true })).filter((f) => statSync(join(dir, f)).isFile());
/** The relative links of a Markdown text, without their anchors. @param {string} text */
const linksOf = (text) => [...text.matchAll(/\]\(([^)#\s]+)(?:#[^)]*)?\)/g)].map((m) => m[1]).filter((l) => !/^[a-z]+:/.test(l));
/** kit/API.md's Views subsection. @param {string} api */
function viewsSection(api) {
  const a = api.indexOf("### Views");
  assert.ok(a >= 0, "kit/API.md has a Views subsection");
  return api.slice(a, api.indexOf("\n## ", a));
}

test("with no mode, run.sh's folder is the 2026-11-29 run's: its task and rules, and a check.sh in the original mode", () => {
  setUp([], (dir) => {
    assert.equal(readFileSync(join(dir, "task.md"), "utf8"), readFileSync(here("../docs/task.md"), "utf8"));
    assert.equal(readFileSync(join(dir, "rules.md"), "utf8"), readFileSync(here("../docs/rules.md"), "utf8"));
    assert.doesNotMatch(readFileSync(join(dir, "check.sh"), "utf8"), /--mode view/);
    for (const f of ["hash.sh", "prescriptions/double-gauss.json", "prescriptions/sonnar.json", "prescriptions/glasses.json", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/draw/README.md"]) assert.ok(existsSync(join(dir, f)), f);
    const check = spawnSync("sh", [join(dir, "check.sh")], { encoding: "utf8" });
    assert.equal(check.status, 1, check.stdout + check.stderr);
    assert.match(check.stdout, /T100/);
    assert.equal(JSON.parse(readFileSync(join(dir, "log.jsonl"), "utf8").trim()).mode, "draw");
  });
  setUp(["draw"], (dir) => assert.equal(readFileSync(join(dir, "task.md"), "utf8"), readFileSync(here("../docs/task.md"), "utf8")));
});

test("a view leg's folder: the view task and rules, a check.sh in view mode, and the kit's documentation", () => {
  setUp(["view"], (dir) => {
    assert.equal(readFileSync(join(dir, "task.md"), "utf8"), readFileSync(here("../docs/view/task.md"), "utf8"));
    assert.equal(readFileSync(join(dir, "rules.md"), "utf8"), readFileSync(here("../docs/view/rules.md"), "utf8"));
    assert.match(readFileSync(join(dir, "check.sh"), "utf8"), /check\.js --mode view /);
    const check = spawnSync("sh", [join(dir, "check.sh")], { encoding: "utf8" });
    assert.equal(check.status, 1, check.stdout + check.stderr);
    assert.match(check.stdout, /T100/);
    assert.equal(JSON.parse(readFileSync(join(dir, "log.jsonl"), "utf8").trim()).mode, "view");
  });
});

test("run.sh refuses a mode that is neither, an existing folder and a relative path", () => {
  const base = mkdtempSync(join(tmpdir(), "lens-trial-run-"));
  try {
    assert.equal(spawnSync("sh", [RUN, join(base, "a"), "none", "canvas"], { env }).status, 2);
    assert.ok(!existsSync(join(base, "a")), "nothing is made for a bad mode");
    assert.equal(spawnSync("sh", [RUN, base, "none", "view"], { env }).status, 2);
    assert.equal(spawnSync("sh", [RUN, "leg", "none", "view"], { env }).status, 2);
  } finally { rmSync(base, { recursive: true, force: true }); }
});

test("a view leg's docs carry every page kit/API.md sends an author to for views, and the host's page on views", () => {
  const links = linksOf(viewsSection(readFileSync(join(REPO, "kit/API.md"), "utf8")));
  assert.ok(links.length >= 3, links.join(" "));
  setUp(["view"], (dir) => {
    for (const l of links) assert.ok(existsSync(resolve(join(dir, "docs/kit"), l)), `${l}, which kit/API.md's Views section links`);
    // kit/define's README sends a view's author on to the host's page for the snapshot and the events
    assert.match(readFileSync(join(dir, "docs/kit/define/README.md"), "utf8"), /\(\.\.\/page\/host\/README\.md#views\)/);
    assert.ok(existsSync(join(dir, "docs/kit/page/host/README.md")));
    // the copies are the kit's own pages
    for (const l of links) assert.equal(readFileSync(resolve(join(dir, "docs/kit"), l), "utf8"), readFileSync(resolve(join(REPO, "kit"), l), "utf8"), l);
  });
});

test("a view leg is handed no worked view: no file of examples/views or of the frozen Lens view, no tag of theirs, and no element defined anywhere in its folder", () => {
  const worked = [...filesUnder(join(REPO, "examples/views")).map((f) => join(REPO, "examples/views", f)), ...filesUnder(join(REPO, "scripts/camera-trial/lens/lensbench")).map((f) => join(REPO, "scripts/camera-trial/lens/lensbench", f)), ...filesUnder(here("../fixtures")).map((f) => join(here("../fixtures"), f))]
    .filter((f) => !f.endsWith(".json"));
  const texts = new Set(worked.map((f) => readFileSync(f, "utf8")));
  assert.ok(texts.size > 10);
  setUp(["view"], (dir) => {
    for (const f of filesUnder(dir)) {
      const text = readFileSync(join(dir, f), "utf8");
      assert.ok(!texts.has(text), `${f} is a copy of a worked package's file`);
      for (const mark of ["dots-field", "dots-table", "badge-label", "lensbench-section", "optic-section"]) assert.ok(!text.includes(mark), `${f} holds ${mark}`);
      // an element is defined in the docs only with a placeholder tag
      for (const m of text.matchAll(/customElements\.define\("([^"]*)"/g)) assert.match(m[1], /^<[^>]+>$/, `${f} defines the element ${m[1]}`);
      // a view's declaration is taught with placeholders: an element's tag in the docs is "<package>-<tag>"
      for (const m of text.matchAll(/element: "([^"]+)"/g)) assert.match(m[1], /^<[a-z]+>-<[a-z]+>$|^<[^>]+>$/, `${f} declares the element ${m[1]}`);
    }
    assert.ok(!existsSync(join(dir, "docs/examples")) && !existsSync(join(dir, "examples")) && !existsSync(join(dir, "lensbench")));
  });
});

test("the view task and rules name what the view checker reads, ask for the view's report, and teach no syntax by example", () => {
  const task = readFileSync(here("../docs/view/task.md"), "utf8"), rules = readFileSync(here("../docs/view/rules.md"), "utf8"), brief = readFileSync(here("../brief.md"), "utf8");
  assert.match(task, /The picture is a view your package declares/);
  assert.match(task, /no stage, your Dialect offers no Draw output/);
  assert.match(task, /It runs no element and cannot see a page/);
  assert.doesNotMatch(task, /on the stage/);
  assert.match(rules, /\*\*R7\. The picture is a declared view\.\*\*/);
  assert.match(rules, /T114/);
  for (const section of ["Difficulty", "What I built", "Where the trace lives", "The view", "Where the docs misled me", "What I guessed", "APIs I fought", "Gaps", "Docs I could not reach", "Checker runs"]) assert.ok(rules.includes(`**${section}**`), section);
  assert.match(brief, /the sections R5 lists/);
  for (const text of [task, rules, brief.slice(brief.indexOf("\n---\n"))]) {
    assert.doesNotMatch(text, /defineUI|defineDialect|defineRuntime|\.wire\(|\.part\(|views:|snapshot|wb-grip|customElements/);
  }
  // the original task and rules are the 2026-11-29 run's, untouched by the view leg
  assert.match(readFileSync(here("../docs/task.md"), "utf8"), /The package's UI shows it on the stage\./);
  assert.equal(dirname(here("../docs/view/task.md")), here("../docs/view"));
});

test("a render leg's folder: the render task and rules, a check.sh in render mode, and the view leg's pages (kit/view's among them, since kit/API.md links it)", () => {
  // leaf X7ckxu: the leg whose views are pure render functions
  setUp(["render"], (dir) => {
    assert.equal(readFileSync(join(dir, "task.md"), "utf8"), readFileSync(here("../docs/render/task.md"), "utf8"));
    assert.equal(readFileSync(join(dir, "rules.md"), "utf8"), readFileSync(here("../docs/render/rules.md"), "utf8"));
    assert.match(readFileSync(join(dir, "check.sh"), "utf8"), /check\.js --mode render /);
    assert.equal(readFileSync(join(dir, "docs/kit/view/README.md"), "utf8"), readFileSync(join(REPO, "kit/view/README.md"), "utf8"));
    assert.ok(existsSync(join(dir, "docs/kit/page/host/README.md")) && existsSync(join(dir, "docs/project/2026-11-29-view-contract-draft.md")));
    for (const l of linksOf(viewsSection(readFileSync(join(REPO, "kit/API.md"), "utf8")))) assert.ok(existsSync(resolve(join(dir, "docs/kit"), l)), `${l}, which kit/API.md's Views section links`);
    const check = spawnSync("sh", [join(dir, "check.sh")], { encoding: "utf8" });
    assert.equal(check.status, 1, check.stdout + check.stderr);
    assert.equal(JSON.parse(readFileSync(join(dir, "log.jsonl"), "utf8").trim()).mode, "render");
  });
});

test("a render leg is handed no worked view: no file of the kit's fixtures, none of their names, and its task and rules hold no line of kit code", () => {
  const roots = [join(REPO, "examples/render"), join(REPO, "examples/views"), here("../fixtures")];
  const texts = new Set(roots.flatMap((r) => filesUnder(r).filter((f) => !f.endsWith(".json")).map((f) => readFileSync(join(r, f), "utf8"))));
  assert.ok(texts.size > 20);
  setUp(["render"], (dir) => {
    for (const f of filesUnder(dir)) {
      const text = readFileSync(join(dir, f), "utf8");
      assert.ok(!texts.has(text), `${f} is a copy of a worked package's file`);
      for (const mark of ["pins-board", "pins-panel", "pins-title", "tag-plate", "optic-section", "optic-panel", "dots-field", "badge-label"]) assert.ok(!text.includes(mark), `${f} holds ${mark}`);
      // a render view is taught with placeholders: its file in the docs is "./<file>.js"
      for (const m of text.matchAll(/render: "([^"]+)"/g)) assert.match(m[1], /^\.\/<[a-z]+>\.js$/, `${f} declares the render file ${m[1]}`);
    }
  });
  const task = readFileSync(here("../docs/render/task.md"), "utf8"), rules = readFileSync(here("../docs/render/rules.md"), "utf8");
  assert.match(task, /drawn by a pure function/);
  assert.match(task, /At least one of the two is also set from inside a view of yours/);
  assert.match(task, /It runs your views' functions/);
  assert.match(task, /It lays out no page and sees no pixels/);
  assert.match(rules, /\*\*R7\. The picture is a declared view, drawn by a pure function\.\*\*/);
  for (const code of ["T114", "T116", "T117"]) assert.ok(rules.includes(code), code);
  for (const section of ["Difficulty", "What I built", "Where the trace lives", "The view", "Where the docs misled me", "What I guessed", "APIs I fought", "Gaps", "Docs I could not reach", "Checker runs"]) assert.ok(rules.includes(`**${section}**`), section);
  for (const text of [task, rules]) assert.doesNotMatch(text, /defineUI|defineDialect|defineRuntime|\.wire\(|\.part\(|views:|snapshot|wb-(?!package)|customElements|render\(|render:/);
});
