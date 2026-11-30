// Where a diagnostic is, as kit/wb prints it: a run diagnostic placed in its part's runtime file, and a diagnostic
// made in a package's module named under that package's folder. A step sequencer playing a synth voice, and a router
// holding instruments (kit/page/host's holders fixture): neither is a game.
// @ts-nocheck: the host's fixtures are untyped

import { test } from "node:test";
import assert from "node:assert/strict";
import { open, play, format, envelope } from "../index.js";
import { loadDiagnostic } from "../diagnostic.js";
import { loadPreset } from "../../page/host/load.js";
import { ENV } from "../../../scripts/wb/env.js";
import { duo, edit, SECOND_PUSH } from "../../../scripts/wb/test/fixture.js";
import { routerWorkbench, routerPackage, ROUTER_GLUE } from "../../page/host/test/holders-fixture.js";
import { hashText, textOf } from "../../package/index.js";

/** The line, from 1, of the first line of a file that holds `part`. */
const lineOf = (text, part) => {
  const n = String(textOf(text) ?? text).split("\n").findIndex((l) => l.includes(part));
  assert.ok(n >= 0, `${part} is in the text`);
  return n + 1;
};
const played = async (source, options = { seconds: 2 }) => play(await open(source, ENV), options, ENV);
const only = (report, code) => {
  const found = report.diagnostics.filter((d) => d.code === code);
  assert.equal(found.length, 1, format(report));
  return found[0];
};

/** The router and its instruments, with edits to the router's runtime. */
async function band(edits = [], glue = ROUTER_GLUE) {
  const packages = await routerWorkbench();
  packages.router = await edit(packages.router, edits.map(([from, to]) => ["router.runtime.js", from, to]));
  return { glue: { path: "band.js", text: glue }, packages };
}

test("an N002 prints the runtime's file and the line of the max it declares, and what to do", async () => {
  const source = await duo({ keys: [SECOND_PUSH] });
  const report = await played(source);
  const d = only(report, "N002");
  assert.equal(d.file, "keys/keys.runtime.js");
  assert.equal(d.line, lineOf(source.packages.keys["keys.runtime.js"], "events: { out: { played"));
  assert.equal(d.port, "out.played");
  assert.equal(d.member, undefined);
  assert.equal(d.fix, "push at most 1 a step, or raise events.out.played in the runtime");
  const rows = format(report).split("\n");
  assert.equal(rows[0], `keys/keys.runtime.js:${d.line}: N002 seq at T=5/4: ${d.message}`);
  assert.equal(rows[1], `  fix: ${d.fix}`);
  assert.deepEqual(envelope(report).result.diagnostics[0], d);
});

test("the file is named under the package's folder", async () => {
  const report = await played({ ...(await duo({ keys: [SECOND_PUSH] })), roots: { keys: "over/there/keys" } });
  assert.equal(only(report, "N002").file, "over/there/keys/keys.runtime.js");
});

test("an N018 prints the member, the push's line, and the members there are", async () => {
  const source = await band([["    return { ticks: s.ticks + 1 };", "    ctx.events.send.nobody.push({ pitch: 1 });\n    return { ticks: s.ticks + 1 };"]]);
  source.packages.router = await edit(source.packages.router, [["router.runtime.js", "for (const member of Object.keys(ctx.events.send)) ctx.events.send[member]", "for (const member of []) []"]]);
  const report = await played(source);
  const d = only(report, "N018");
  assert.deepEqual([d.part, d.port, d.member, d.file], ["desk", "out.send", "nobody", "router/router.runtime.js"]);
  assert.equal(d.line, lineOf(source.packages.router["router.runtime.js"], "send.nobody"));
  assert.equal(d.fix, "push to a member of out.send: low.ring, high.ring, feet.hit");
  assert.ok(format(report).includes(`router/router.runtime.js:${d.line}: N018 desk.out.send.nobody at T=0: ${d.message}\n  fix: ${d.fix}\n`), format(report));
});

test("an N018 where the push is not one place in the runtime is placed at its step", async () => {
  const source = await band([["    return { ticks: s.ticks + 1 };", "    ctx.events.send.nobody.push({ pitch: 1 });\n    return { ticks: s.ticks + 1 };"]]);
  const d = only(await played(source), "N018");
  assert.equal(d.line, lineOf(source.packages.router["router.runtime.js"], "step: (s, ctx)"));
});

test("a push through `events` taken apart or passed on is placed at the step, never at another push", async () => {
  for (const hidden of ["const { send } = ctx.events; send.nobody.push({ pitch: 1 });", "const out = ctx.events; out.send.nobody.push({ pitch: 1 });", "((out) => out.send.nobody.push({ pitch: 1 }))(ctx.events);"]) {
    const source = await band([["    return { ticks: s.ticks + 1 };", `    ${hidden}\n    return { ticks: s.ticks + 1 };`]]);
    const d = only(await played(source), "N018");
    assert.equal(d.line, lineOf(source.packages.router["router.runtime.js"], "step: (s, ctx)"), hidden);
  }
});

test("a throw and a state that does not fit name the runtime's file and no line", async () => {
  for (const [code, to] of [["N004", "{ throw new Error(\"no\"); "], ["N002", "{ return { beat: \"x\" }; "]]) {
    const report = await played(await duo({ keys: [["keys.runtime.js", "step: (s, { events }) => {", `step: (s, { events }) => ${to}`]] }));
    const d = only(report, code);
    assert.equal(d.file, "keys/keys.runtime.js", code);
    assert.equal(d.line, undefined, code);
    assert.ok(d.fix, code);
  }
});

test("a max the runtime declares elsewhere than in its defineRuntime object gives the file and no line", async () => {
  const report = await played(await duo({ keys: [SECOND_PUSH, ["keys.runtime.js", "events: { out: { played: 1 } },", "events: LIMITS,"], ["keys.runtime.js", "// Four beats", "const LIMITS = { out: { played: 1 } };\n// Four beats"]] }));
  const d = only(report, "N002");
  assert.deepEqual([d.file, d.line], ["keys/keys.runtime.js", undefined]);
  assert.ok(format(report).startsWith("keys/keys.runtime.js: N002 seq at T=5/4: "), format(report));
});

test("a to member with no part behind it is an N019 warning row, naming the member, and no error", async () => {
  const glue = ROUTER_GLUE.replace("    .part(desk).part(low).part(high).part(feet)\n", "    .part(desk).part(low).part(high)\n");
  assert.notEqual(glue, ROUTER_GLUE);
  const report = await played(await band([], glue));
  const d = only(report, "N019");
  assert.deepEqual([d.severity, d.part, d.member], ["warning", "desk", "feet.hit"]);
  assert.match(format(report), /^warning N019 desk\.out\.send\.feet\.hit: part 'desk'/m);
});

/** A bell package whose Grammar module also exports a function that makes a bell, so its warning is made there. */
async function lowBellBand() {
  const packages = await routerWorkbench();
  const grammar = `${packages.bell["bell.grammar.js"]}export const lowBell = () => bell("low").size(7);\n`;
  const manifest = JSON.parse(packages.bell["wb-package.json"]);
  manifest.files["bell.grammar.js"] = await hashText(grammar);
  packages.bell = { ...packages.bell, "bell.grammar.js": grammar, "wb-package.json": JSON.stringify(manifest) };
  const glue = ROUTER_GLUE.replace('import { bell } from "bell";', 'import { bell, lowBell } from "bell";').replace('const low = bell("low")\n    .size(3);', "const low = lowBell();");
  assert.ok(glue.includes("lowBell()"));
  return { grammar, source: { glue: { path: "band.js", text: glue }, packages, roots: { bell: "somewhere/bell" } } };
}

test("a composition warning made in a package's module is printed at that file, under the package's folder", async () => {
  const { grammar, source } = await lowBellBand();
  const report = await played(source, { seconds: 0.25 });
  const d = only(report, "Q101");
  assert.equal(d.file, "somewhere/bell/bell.grammar.js");
  assert.equal(d.line, lineOf(grammar, "export const lowBell"));
  assert.ok(d.text.startsWith(`warning: somewhere/bell/bell.grammar.js:${d.line}: Q101 `), d.text);
});

test("in a package's own example, a warning made in another of its modules is printed under the package's folder, and the example's own keeps its name", async () => {
  const files = await routerPackage();
  const parts = `import { bell } from "./bell.grammar.js";\nexport const lowBell = () => bell("low").size(7);\n`;
  const example = String(files["examples/two.js"]).replace('import { bell } from "../bell.grammar.js";', 'import { bell } from "../bell.grammar.js";\nimport { lowBell } from "../parts.js";').replace('const low = bell("low")\n    .size(3);', 'const low = lowBell();\n  const high = bell("high").size(8);').replace(".instrument(feet)", ".instrument(feet).instrument(high)");
  const manifest = JSON.parse(files["wb-package.json"]);
  manifest.files["parts.js"] = await hashText(parts);
  manifest.files["examples/two.js"] = await hashText(example);
  manifest.lib.push("parts.js");
  const loaded = await loadPreset({ packages: { router: { ...files, "parts.js": parts, "examples/two.js": example, "wb-package.json": JSON.stringify(manifest) } }, package: "router", example: "examples/two.js" }, ENV);
  const found = loaded.diagnostics.filter((d) => d.code === "Q101").map((d) => loadDiagnostic(d, { router: "somewhere/router" }, loaded));
  assert.deepEqual(found.map((d) => d.file).sort(), ["examples/two.js", "somewhere/router/parts.js"]);
  for (const d of found) assert.ok(d.text.startsWith(`warning: ${d.file}:${d.line}: Q101 `), d.text);
});
