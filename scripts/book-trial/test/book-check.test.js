// The book checker's contracts: link parsing, name resolution against a workbench's sources, and the six
// rules of the dogfood plan. A fake `check` stands in for `wb`; the CLI test uses a fake `wb` on PATH.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, readdirSync, mkdirSync, mkdtempSync, writeFileSync, readFileSync, existsSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { parseLink, extractLinks, extractFences } from "../links.mjs";
import { scanWorkbench } from "../sources.mjs";
import { checkBook } from "../book-check.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const tiny = join(here, "../fixtures/tiny");

/** A fake check: a workbench (the file's folder, packages too) or fence holding BROKEN does not check. */
const fakeCheck = (/** @type {string} */ file) => {
  const dir = dirname(file);
  const texts = [readFileSync(file, "utf8")];
  for (const f of readdirSync(dir, { recursive: true, encoding: "utf8" })) if (f.endsWith(".bench")) texts.push(readFileSync(join(dir, f), "utf8"));
  return texts.some((t) => t.includes("BROKEN")) ? { ok: false, out: "E001 broken" } : { ok: true, out: "ok" };
};

const QS = `# Tiny dial

A dial for the sound of one tone.

1. [Open the loud one](wb:open?name=loud) and see the level jump.
2. [Turn the gain up](wb:set?param=gain&value=0.8), then watch the readout.
3. [Show the editor](wb:show?pane=editor) and see that [the text is the program](wb:reveal?file=tiny.bench&name=gain).
4. Try [a softer patch](wb:open?name=soft) next.
`;

/** A workbench copy with a book of the given pages (file name to text). */
function leg(/** @type {Record<string, string>} */ pages, /** @type {{ full?: boolean }} */ opts = {}) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "book-check-")));
  cpSync(tiny, root, { recursive: true });
  mkdirSync(join(root, "book"));
  for (const [name, text] of Object.entries(pages)) writeFileSync(join(root, "book", name), text);
  return { root, run: () => checkBook(root, { runCheck: fakeCheck, full: opts.full === true }) };
}

/** @param {{ rules: { n: number, status: string, lines: string[] }[] }} r */
const rule = (r, /** @type {number} */ n) => /** @type {{ status: string, lines: string[] }} */ (r.rules.find((x) => x.n === n));

test("parseLink reads verb and arguments, percent-decoded", () => {
  const p = parseLink("wb:edit?file=a.bench&find=x%20%3D%201&with=x%20%3D%202%26y");
  assert.deepEqual(p.errors, []);
  assert.equal(p.verb, "edit");
  assert.deepEqual(p.args, { file: "a.bench", find: "x = 1", with: "x = 2&y" });
});

test("parseLink accepts the bare verbs and the argument sets of the table", () => {
  for (const t of ["wb:pause", "wb:resume", "wb:seek?t=2.5", "wb:ask?q=why", "wb:action?name=a", "wb:play?log=book/s.json",
    "wb:book?page=quick-start", "wb:book?page=a&at=b", "wb:set?path=x.y&value=1", "wb:set?param=x&value=1",
    "wb:control?name=k&value=1", "wb:control?name=k&press=b", "wb:control?name=k&index=2&hold=0.5",
    "wb:reveal?file=f&name=n", "wb:reveal?file=f&find=t", "wb:show?pane=editor", "wb:open?name=a"]) {
    assert.deepEqual(parseLink(t).errors, [], t);
  }
});

test("parseLink refuses an unknown verb, an unknown or missing argument and a bad combination", () => {
  assert.match(parseLink("wb:zoom?level=2").errors[0], /unknown verb "zoom"/);
  assert.match(parseLink("wb:set?param=x&val=1").errors.join(" "), /unknown argument "val"/);
  assert.match(parseLink("wb:set?param=x").errors.join(" "), /needs/);
  assert.match(parseLink("wb:set?param=x&path=y&value=1").errors.join(" "), /not both/);
  assert.match(parseLink("wb:control?name=k&value=1&press=b").errors.join(" "), /one of/);
  assert.match(parseLink("wb:reveal?file=f").errors.join(" "), /name or find/);
  assert.match(parseLink("wb:open").errors.join(" "), /needs/);
  assert.match(parseLink("wb:open?name").errors.join(" "), /name=value/);
  assert.match(parseLink("wb:pause?x=1").errors.join(" "), /unknown argument "x"/);
  assert.match(parseLink("wb:open?name=a&name=b").errors.join(" "), /twice/);
});

test("extractLinks finds links with line numbers, balanced parens, and skips code", () => {
  const md = "# T\n\n[a](wb:open?name=x) and [b](https://example.com) and [c](wb:edit?file=f&find=g(1)&with=g(2)).\n\n`[no](wb:open?name=y)`\n\n```\n[no](wb:open?name=z)\n```\n";
  const links = extractLinks(md);
  assert.deepEqual(links.map((l) => [l.text, l.target, l.line]), [
    ["a", "wb:open?name=x", 3],
    ["b", "https://example.com", 3],
    ["c", "wb:edit?file=f&find=g(1)&with=g(2)", 3],
  ]);
});

test("a wb: link with an unbalanced parenthesis is kept and flagged: Markdown would not make it a link", () => {
  const links = extractLinks("[a](wb:edit?file=f&find=op(m&with=op(n) and more\n");
  assert.equal(links.length, 1);
  assert.equal(links[0].unclosed, true);
  const r = leg({ "quick-start.md": QS + "\n[x](wb:edit?file=tiny.bench&find=op(m&with=op(n) and more\n" }).run();
  assert.equal(rule(r, 2).status, "FAIL");
  assert.match(rule(r, 2).lines.join("\n"), /parenthes/);
});

test("extractFences reads the info string, the body and the file attribute", () => {
  const md = "text\n\n```bench\nbench 1\nlet a = 1\n```\n\n```bench file=tiny.bench\nlet gain\n```\n\n```\nplain\n```\n";
  const f = extractFences(md);
  assert.equal(f.length, 3);
  assert.deepEqual([f[0].lang, f[0].file, f[0].line], ["bench", undefined, 3]);
  assert.equal(f[0].body, "bench 1\nlet a = 1\n");
  assert.deepEqual([f[1].lang, f[1].file], ["bench", "tiny.bench"]);
  assert.equal(f[2].lang, "");
});

test("scanWorkbench reads names from the entry and its packages", () => {
  const m = scanWorkbench(tiny);
  assert.deepEqual([...m.pubLets].sort(), ["loud", "tiny"]);
  assert.deepEqual([...m.lets].sort(), ["gain", "knob", "loud", "tiny", "tone"]);
  assert.deepEqual(m.params.get("gain"), { lo: 0, hi: 1 });
  assert.deepEqual(m.params.get("tone"), { lo: 100, hi: 2000 });
  assert.deepEqual([...m.controls.keys()].sort(), ["hit", "level", "mode", "pads"]);
  assert.equal(m.controls.get("pads"), "triggers");
  assert.deepEqual([...m.actions], ["reset"]);
  assert.deepEqual([...m.views], ["scope"], "fn text in a language block is not a view");
  assert.deepEqual([...m.examples], ["soft"]);
  assert.equal(m.hasClock, false);
});

test("a book that follows every rule passes rules 1 to 5, and 6 is not applicable", () => {
  const r = leg({ "quick-start.md": QS }).run();
  assert.deepEqual(r.rules.map((x) => [x.n, x.status]), [[1, "PASS"], [2, "PASS"], [3, "PASS"], [4, "PASS"], [5, "PASS"], [6, "NA"]]);
  assert.deepEqual([r.passed, r.total], [5, 5]);
});

test("rule 1: missing quick start, bad heading, no paragraph, step count, step without a link", () => {
  assert.equal(rule(leg({ "other.md": "# x\n\ntext\n" }).run(), 1).status, "FAIL");
  const bad = (/** @type {string} */ text, /** @type {RegExp} */ re) => {
    const x = rule(leg({ "quick-start.md": text }).run(), 1);
    assert.equal(x.status, "FAIL", text);
    assert.match(x.lines.join("\n"), re);
  };
  bad(QS.replace("# Tiny dial", "Tiny dial"), /heading/);
  bad("# T\n\n1. [a](wb:open?name=loud)\n2. [b](wb:open?name=tiny)\n3. [c](wb:open?name=soft)\n", /paragraph/);
  bad("# T\n\nPara.\n\n1. [a](wb:open?name=loud)\n2. [b](wb:open?name=tiny)\n", /steps/);
  bad("# T\n\nPara.\n\n" + [1, 2, 3, 4, 5, 6, 7, 8].map((n) => `${n}. [a](wb:open?name=loud)`).join("\n") + "\n", /steps/);
  bad(QS.replace("2. [Turn the gain up](wb:set?param=gain&value=0.8), then watch the readout.", "2. Turn the gain up."), /step 2/);
});

test("rule 1: over 400 words is a note, not a fail", () => {
  const r = leg({ "quick-start.md": QS + "\n" + "word ".repeat(420) + "\n" }).run();
  assert.equal(rule(r, 1).status, "PASS");
  assert.match(r.notes.join("\n"), /words/);
});

test("rule 2: an unknown verb or argument fails", () => {
  const r = leg({ "quick-start.md": QS.replace("wb:show?pane=editor", "wb:display?pane=editor") }).run();
  assert.equal(rule(r, 2).status, "FAIL");
  assert.match(rule(r, 2).lines.join("\n"), /quick-start\.md:\d+.*unknown verb "display"/);
  const r2 = leg({ "quick-start.md": QS.replace("name=loud", "title=loud") }).run();
  assert.match(rule(r2, 2).lines.join("\n"), /unknown argument "title"/);
});

test("rule 2: the angle-bracket spelling is refused, and an ordinary link is a note", () => {
  const r = leg({ "quick-start.md": QS + "\n[x](<wb:set gain 8>) [y](http://a.example) [z](https://b.example)\n" }).run();
  assert.match(rule(r, 2).lines.join("\n"), /angle/);
  assert.match(r.notes.join("\n"), /http:\/\/a\.example/);
  assert.ok(!r.notes.join("\n").includes("https://b.example"));
});

/** One failing replacement at a time, each expected to fail rule 3 with a reason. */
const names = /** @type {[string, string, RegExp][]} */ ([
  ["name=loud", "name=quiet", /no Program or example "quiet"/],
  ["param=gain&value=0.8", "param=volume&value=0.8", /no param "volume"/],
  ["param=gain&value=0.8", "param=gain&value=7", /outside 0\.\.\.1/],
  ["param=gain&value=0.8", "param=gain&value=loud", /number/],
  ["pane=editor", "pane=oscilloscope", /no pane "oscilloscope"/],
  ["pane=editor", "pane=text", /no pane "text"/],
  ["name=gain)", "name=nothing)", /declaration "nothing"/],
  ["file=tiny.bench&name=gain", "file=nofile.bench&name=gain", /no file/],
  ["file=tiny.bench&name=gain", "file=../x.bench&name=gain", /outside/],
]);
for (const [from, to, re] of names) {
  test(`rule 3 fails: ${to}`, () => {
    const r = leg({ "quick-start.md": QS.replace(from, to) }).run();
    assert.equal(rule(r, 3).status, "FAIL");
    assert.match(rule(r, 3).lines.join("\n"), re);
    assert.equal(rule(r, 2).status, "PASS", "the link still parses");
  });
}

test("rule 3 passes: open by example stem, control, action, view, scoped names, find, book and set path", () => {
  const find = "param(0.5%2C%20in%3A%200.0...1.0)";
  const page = [
    "# T", "", "Para.", "",
    "1. [a](wb:open?name=soft)",
    "2. [b](wb:control?name=level&value=0.5) [b2](wb:control?name=knob.level&value=0.5) [b3](wb:control?name=hit&press=go) [b4](wb:control?name=pads&index=1&hold=0.5)",
    "3. [c](wb:action?name=reset) [d](wb:show?pane=scope) [e](wb:show?pane=knob.scope) [f](wb:show?pane=diagnostics)",
    `4. [g](wb:reveal?file=tiny.bench&find=${find}) [h](wb:set?path=tiny.knob.level&value=0.3) [i](wb:book?page=quick-start&at=t) [j](wb:ask?q=hello)`,
    "",
  ].join("\n");
  const r = leg({ "quick-start.md": page }).run();
  assert.deepEqual(rule(r, 3).lines, []);
  assert.equal(rule(r, 3).status, "PASS");
  assert.match(r.notes.join("\n"), /set\?path.*by hand/);
});

test("rule 3: a control link must fit the control's kind, and an unknown action or control fails", () => {
  const bad = (/** @type {string} */ link, /** @type {RegExp} */ re) => {
    const r = leg({ "quick-start.md": QS + `\n[x](${link})\n` }).run();
    assert.equal(rule(r, 3).status, "FAIL", link);
    assert.match(rule(r, 3).lines.join("\n"), re);
  };
  bad("wb:control?name=hit&value=1", /press/);
  bad("wb:control?name=level&press=go", /value/);
  bad("wb:control?name=pads&value=1", /index/);
  bad("wb:control?name=nothing&value=1", /no control "nothing"/);
  bad("wb:action?name=nothing", /no action "nothing"/);
  bad("wb:book?page=ghost", /no page "ghost"/);
  bad("wb:book?page=quick-start&at=ghost", /no heading "ghost"/);
  bad("wb:play?log=book/ghost.json", /no log/);
  bad("wb:seek?t=2", /no clock/);
});

test("rule 3: an open name in both lists is ambiguous; a reveal find must occur once", () => {
  const dup = leg({ "quick-start.md": QS + "\n[x](wb:open?name=soft)\n" });
  writeFileSync(join(dup.root, "tiny.bench"), readFileSync(join(dup.root, "tiny.bench"), "utf8") + "\npub let soft = Workbench()\n");
  assert.match(rule(dup.run(), 3).lines.join("\n"), /both/);
  const many = leg({ "quick-start.md": QS + "\n[x](wb:reveal?file=tiny.bench&find=Workbench())\n" }).run();
  assert.match(rule(many, 3).lines.join("\n"), /occurs 2 times/);
  const none = leg({ "quick-start.md": QS + "\n[x](wb:reveal?file=tiny.bench&find=zzz)\n" }).run();
  assert.match(rule(none, 3).lines.join("\n"), /not found/);
});

test("rule 4: an edit applies to a copy and the copy must check", () => {
  const ok = QS + "\n[x](wb:edit?file=tiny.bench&find=0.5%2C%20in&with=0.6%2C%20in)\n";
  const good = leg({ "quick-start.md": ok });
  const r = good.run();
  assert.equal(rule(r, 4).status, "PASS");
  assert.match(readFileSync(join(good.root, "tiny.bench"), "utf8"), /param\(0\.5, in/, "the leg's own files are not touched");
  const broken = leg({ "quick-start.md": QS + "\n[x](wb:edit?file=tiny.bench&find=0.5%2C%20in&with=BROKEN)\n" }).run();
  assert.equal(rule(broken, 4).status, "FAIL");
  assert.match(rule(broken, 4).lines.join("\n"), /does not check.*E001/);
  const missing = leg({ "quick-start.md": QS + "\n[x](wb:edit?file=tiny.bench&find=zzz&with=a)\n" }).run();
  assert.match(rule(missing, 4).lines.join("\n"), /not found/);
  const twice = leg({ "quick-start.md": QS + "\n[x](wb:edit?file=tiny.bench&find=Workbench()&with=a)\n" }).run();
  assert.match(rule(twice, 4).lines.join("\n"), /occurs 2 times/);
  const inPackage = leg({ "quick-start.md": QS + "\n[x](wb:edit?file=packages/dial/dial.bench&find=%22dial%22&with=BROKEN)\n" }).run();
  assert.equal(rule(inPackage, 4).status, "FAIL", "an edit to a package file is checked through the entry");
});

test("rule 5: a bench fence must check, and a file fence's lines must occur in order", () => {
  const fence = (/** @type {string} */ f) => QS + "\n" + f + "\n";
  const okf = leg({ "quick-start.md": fence("```bench\nbench 1\nlet a = 1\n```") }).run();
  assert.equal(rule(okf, 5).status, "PASS");
  const bad = leg({ "quick-start.md": fence("```bench\nbench 1\nBROKEN\n```") }).run();
  assert.equal(rule(bad, 5).status, "FAIL");
  assert.match(rule(bad, 5).lines.join("\n"), /fence.*does not check/);
  const quoted = leg({ "quick-start.md": fence("```bench file=tiny.bench\nlet gain = param(0.5, in: 0.0...1.0)\n\n  .part(knob)\n```") }).run();
  assert.equal(rule(quoted, 5).status, "PASS");
  const order = leg({ "quick-start.md": fence("```bench file=tiny.bench\n  .part(knob)\nlet gain = param(0.5, in: 0.0...1.0)\n```") }).run();
  assert.match(rule(order, 5).lines.join("\n"), /line 2.*not found/);
  const nofile = leg({ "quick-start.md": fence("```bench file=ghost.bench\nlet a\n```") }).run();
  assert.match(rule(nofile, 5).lines.join("\n"), /no file/);
});

const CH = (/** @type {string} */ title, /** @type {number} */ links = 3, /** @type {boolean} */ keys = true) =>
  `# ${title}\n\nWhat this chapter is about.\n\n## Section\n\nProse.\n\n### Try it\n\n` +
  Array.from({ length: links }, (_, i) => `${i + 1}. [step](wb:open?name=loud) see it.`).join("\n") +
  "\n\n" + (keys ? "## Key points\n\n- one\n- two\n" : "");
const CONTENTS = "# Contents\n\n- [Gain](wb:book?page=01-gain): the gain.\n- Tone: the tone.\n";

test("rule 6: chapters with a summary, three links and key points, and a contents list naming every chapter", () => {
  const pages = { "quick-start.md": QS, "contents.md": CONTENTS, "01-gain.md": CH("Gain"), "02-tone.md": CH("Tone") };
  const r = leg(pages, { full: true }).run();
  assert.equal(rule(r, 6).status, "PASS", rule(r, 6).lines.join("\n"));
  assert.deepEqual([r.passed, r.total], [6, 6]);
  assert.equal(rule(leg(pages).run(), 6).status, "PASS", "chapters make rule 6 apply even without full");
});

test("rule 6: a contents list is required only when the whole book was asked for", () => {
  const pages = { "quick-start.md": QS, "01-gain.md": CH("Gain") };
  assert.equal(rule(leg(pages).run(), 6).status, "PASS");
  assert.match(rule(leg(pages, { full: true }).run(), 6).lines.join("\n"), /contents\.md/);
});

test("a check leaves no temporary folder in the leg", () => {
  const l = leg({ "quick-start.md": QS + "\n[x](wb:edit?file=tiny.bench&find=0.5%2C%20in&with=0.6%2C%20in)\n\n```bench\nbench 1\n```\n" });
  l.run();
  assert.deepEqual(readdirSync(l.root, { encoding: "utf8" }).filter((f) => f.startsWith(".book-tmp")), []);
});

test("rule 6 fails: few links, no key points, no summary, a chapter the contents omits, no contents, no chapters", () => {
  const base = { "quick-start.md": QS, "contents.md": CONTENTS, "01-gain.md": CH("Gain"), "02-tone.md": CH("Tone") };
  const bad = (/** @type {Record<string, string>} */ over, /** @type {RegExp} */ re, full = true) => {
    const x = rule(leg({ ...base, ...over }, { full }).run(), 6);
    assert.equal(x.status, "FAIL", JSON.stringify(over));
    assert.match(x.lines.join("\n"), re);
  };
  bad({ "02-tone.md": CH("Tone", 2) }, /02-tone\.md.*3 live links/);
  bad({ "02-tone.md": CH("Tone", 3, false) }, /key points/);
  bad({ "02-tone.md": "# Tone\n\n## Section\n\n[a](wb:open?name=loud) [b](wb:open?name=loud) [c](wb:open?name=loud)\n\n## Key points\n\n- a\n" }, /summary/);
  bad({ "03-extra.md": CH("Extra Chapter") }, /contents.*Extra Chapter/);
  const noContents = { ...base };
  delete (/** @type {any} */ (noContents))["contents.md"];
  assert.match(rule(leg(noContents, { full: true }).run(), 6).lines.join("\n"), /contents\.md/);
  assert.match(rule(leg({ "quick-start.md": QS }, { full: true }).run(), 6).lines.join("\n"), /no chapter/);
});

test("a page other than the quick start is checked by rules 2 to 5 too", () => {
  const r = leg({ "quick-start.md": QS, "01-gain.md": CH("Gain").replace("name=loud", "name=ghost") }).run();
  assert.match(rule(r, 3).lines.join("\n"), /01-gain\.md:\d+/);
});

test("the CLI prints a line per rule and RESULT n/m, and exits 1 on a failure", () => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "book-cli-")));
  cpSync(tiny, root, { recursive: true });
  mkdirSync(join(root, "book"));
  writeFileSync(join(root, "book/quick-start.md"), QS);
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  writeFileSync(join(fake, "wb"), "#!/bin/sh\nfor last; do :; done\ngrep -q BROKEN \"$last\" && { echo E001; exit 1; }\necho ok\n");
  chmodSync(join(fake, "wb"), 0o755);
  const env = { ...process.env, PATH: `${fake}:${process.env.PATH}` };
  const sh = join(here, "../check-book.sh");
  const pass = spawnSync("bash", [sh, root], { env, encoding: "utf8" });
  assert.equal(pass.status, 0, pass.stdout + pass.stderr);
  assert.match(pass.stdout, /PASS rule 1/);
  assert.match(pass.stdout, /RESULT: 5\/5/);
  assert.ok(existsSync(`${root}.run/check.txt`), "check.txt lands in the run folder beside the leg");
  assert.match(readFileSync(`${root}.run/check.txt`, "utf8"), /RESULT: 5\/5/);
  writeFileSync(join(root, "book/quick-start.md"), QS.replace("wb:show?pane=editor", "wb:show?pane=nope"));
  const fail = spawnSync("bash", [sh, root], { env, encoding: "utf8" });
  assert.equal(fail.status, 1);
  assert.match(fail.stdout, /FAIL rule 3/);
  assert.match(fail.stdout, /RESULT: 4\/5/);
});

test("check-book.sh runs from inside the leg folder when the run folder cannot be written", () => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "book-cli2-")));
  cpSync(tiny, root, { recursive: true });
  for (const f of ["check-book.sh", ...readdirSync(join(here, "..")).filter((x) => x.endsWith(".mjs"))]) cpSync(join(here, "..", f), join(root, f));
  mkdirSync(join(root, "book"));
  writeFileSync(join(root, "book/quick-start.md"), QS);
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  writeFileSync(join(fake, "wb"), "#!/bin/sh\necho ok\n");
  chmodSync(join(fake, "wb"), 0o755);
  const r = spawnSync("bash", ["./check-book.sh", "."], { cwd: root, env: { ...process.env, PATH: `${fake}:${process.env.PATH}` }, encoding: "utf8" });
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /RESULT: 5\/5/);
});
