// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// The render check's W009 against the host itself (issue wBZMvp). An independent review found the check passing seven
// classes of markup the host refuses on every event, and refusing three things the host takes: it re-decided the
// host's rules from the declarations. Each case here plants markup in the render fixture's panel (examples/render),
// runs the check as a load runs it, and then sends the host what the shell would send for that element, by the
// shell's own functions (gestureOf, sendDetail, bindDetail, inputValue, clampInput) on an element with the value a
// person gave it. The check and the host must agree: a W code when the host refuses, none when it takes.
// The serve-beyond Controls are an FM voice's per-operator level (keyed, each instance with its own range) and a
// lens's glass picker (a bound choice).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../load.js";
import { loadRenders, headless, renderDiagnostics } from "../view-check.js";
import { createSession } from "../session.js";
import { plant, RENDER_FIXTURE } from "../fixtures/render-fixture.js";
import { parseMarkup, walkMarkup, gestureOf, sendDetail, bindDetail, inputValue, clampInput, checkRender } from "../../../view/index.js";
import { createElementEvents } from "../element-events.js";
import { misfit } from "../../../define/params.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), compose: kit("compose/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
};
const dir = (p) => fileURLToPath(new URL(`../../../../${RENDER_FIXTURE.dir}/${p}`, import.meta.url));
const PACKAGES = Object.fromEntries(RENDER_FIXTURE.packages.map((n) => [n, readPackageDir(dir(n))]));
const GLUE = readFileSync(dir(RENDER_FIXTURE.glue), "utf8");

/**
 * Plants `markup` in the panel and gives the check's W diagnostics and the host's answer to each planted element
 * (those whose id starts `x-`), driven with the value a person gave it (`person[id]`, else its own attributes).
 * `ui`, `glue` and `files` change the fixture's UI, glue and other files first.
 */
async function probe({ markup, ui, glue, files = {}, person = {} }) {
  let pins = await plant(PACKAGES.pins, "pins-panel.js", (t) => t.replace('<p id="pins-clock"', `${markup}<p id="pins-clock"`));
  if (ui) pins = await plant(pins, "pins.ui.js", ui);
  for (const [f, change] of Object.entries(files)) pins = await plant(pins, f, change);
  const loaded = await loadWorkbench({ packages: { ...PACKAGES, pins }, glue: { path: RENDER_FIXTURE.glue, text: glue ? glue(GLUE) : GLUE } }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error" && !/^W/.test(d.code)).map((d) => `${d.code} ${d.message}`), [], "the planted workbench loads");
  const check = loaded.diagnostics.filter((d) => /^W/.test(d.code)).map((d) => `${d.code} ${d.message}`);
  const { renders } = await loadRenders(loaded, env.importUrl);
  const h = headless();
  const staged = [];
  const session = createSession(loaded, { context: h.context, requestFrame: h.requestFrame, onStage: (ds) => staged.push(...ds), onCommit: () => {} });
  session.page.unlock?.(); session.start(); h.frames(3);
  const parsed = parseMarkup(renders["board.view.panel"](session.viewSnapshot("board", "panel")));
  assert.ok(parsed.ok);
  const host = [];
  walkMarkup(parsed.nodes, (n) => {
    const id = n.attrs.id;
    if (!id?.startsWith("x-")) return;
    // the page holds an HTML attribute's name in lower case
    const attrs = Object.fromEntries(Object.entries(n.attrs).map(([k, v]) => [k.toLowerCase(), v]));
    const g = gestureOf({ tag: n.tag, attrs, children: [] }).gesture;
    if (!g || g.kind === "grip") return;
    const el = { localName: n.tag, type: n.tag === "input" ? attrs.type ?? "text" : n.tag, value: person[id]?.value ?? attrs.value ?? "", checked: person[id]?.checked ?? "checked" in attrs, min: attrs.min ?? "", max: attrs.max ?? "" };
    const detail = g.kind === "send" ? sendDetail(g, h.ms) : bindDetail(g, clampInput(inputValue(el), el), "commit", h.ms);
    staged.length = 0;
    const before = new Set(session.page.diagnostics ?? []);
    const refused = [...(session.viewEvent("board", g.event, detail, "panel") ?? [])];
    h.frames(2);
    refused.push(...staged, ...(session.page.diagnostics ?? []).filter((d) => !before.has(d) && d.severity === "error"));
    host.push({ id, detail, refused: refused.map((r) => `${r.code} ${r.message}`) });
  });
  session.stop();
  return { check, host, refused: host.some((e) => e.refused.length > 0) };
}
/** The check and the host agree that the host refuses: a W code matching `code`, and a refusal matching `by`. */
async function refusedBoth(c, code, by) {
  const r = await probe(c);
  assert.ok(r.refused, `the host refuses: ${JSON.stringify(r.host)}`);
  assert.ok(r.host.some((e) => e.refused.some((x) => by.test(x))), `the host's refusal is ${by}: ${JSON.stringify(r.host.map((e) => e.refused))}`);
  assert.ok(r.check.length > 0, "FALSE PASS: the check is silent and the host refuses");
  assert.ok(r.check.some((d) => code.test(d)), `the check says ${code}: ${r.check.join("\n")}`);
  return r;
}
/** The check and the host agree that the host takes it. */
async function takenBoth(c) {
  const r = await probe(c);
  assert.deepEqual(r.host.flatMap((e) => e.refused), [], "the host takes it");
  assert.ok(r.host.length > 0, "an event was sent");
  assert.deepEqual(r.check, [], "FALSE REFUSAL: the check refuses what the host takes");
  return r;
}

test("the fixture as it is, and a valid click, are clean on both sides", async () => {
  await takenBoth({ markup: `<button id="x-a" wb-control="gain" wb-value='{"value": 0.25}'>q</button>` });
});

test("finding 1: a gesture attribute in upper case sends on the page, and is judged as the lower-case one", async () => {
  await refusedBoth({ markup: `<button id="x-a" WB-CONTROL="gain" WB-VALUE='{"value": 999}'>q</button>` }, /^W009 .*sends \{"value":999\}.*N012/, /N012 .*above the maximum 1/);
  await refusedBoth({ markup: `<button id="x-a" Wb-Control="nope" Wb-Value='{"value": 1}'>q</button>` }, /^W005 .*wb-control="nope"/, /N013/);
  await refusedBoth({ markup: `<input id="x-a" type="number" WB-PARAM="tilt"/>`, person: { "x-a": { value: "500" } } }, /^W009 .*<input type="number" wb-param="tilt"> can send .*N008/, /N008 .*-40\.\.40/);
  // written twice in two cases: the page keeps one, and which is the browser's to say, so it is refused unread
  const twice = await probe({ markup: `<button id="x-a" wb-control="gain" wb-value='{"value": 0.5}' WB-VALUE='{"value": 999}'>q</button>` });
  assert.equal(twice.check.length, 1);
  assert.match(twice.check[0], /^W007 .*wb-value and WB-VALUE are one attribute/);
});

test("finding 2: wb-edit to an argument is judged by the page's own writeProblem and build: a target that is not there, a value that does not build", async () => {
  await refusedBoth({ markup: `<button id="x-a" wb-edit="arg.nonsense" wb-value="1">q</button>` }, /^W009 .*<button wb-edit="arg\.nonsense"> sends 1, which the host refuses: H011 .*no call of part board's Program is at arg\.nonsense/, /H011/);
  await refusedBoth({ markup: `<button id="x-a" wb-edit="arg." wb-value='"x"'>q</button>` }, /^W009 .*H011/, /H011/);
  await refusedBoth({ markup: `<input id="x-a" type="number" wb-edit="arg.nonsense"/>`, person: { "x-a": { value: "3" } } }, /^W009 .*<input type="number" wb-edit="arg\.nonsense"> can send .*H011/, /H011/);
  // an argument that is there: the address the state gives (the Grip `move` writes the same one)
  await takenBoth({ markup: `<button id="x-a" wb-edit="\${state.pins[0].at}" wb-value="[44, 33]">q</button>` });
  await refusedBoth({ markup: `<button id="x-a" wb-edit="\${state.pins[0].at}" wb-value='"left"'>q</button>` }, /^W009 .*sends "left", which the host refuses: H012/, /H012/);
});

// a lens's glass picker: a choice the fixture's part takes as an Event input, wired from the page
const picker = {
  ui: (t) => t.replace(`mode: { kind: "choice"`, `glass: { kind: "choice", options: ["BK7", "SF11"], value: "BK7", label: "Glass" },\n    mode: { kind: "choice"`),
  glue: (t) => t.replace(`.wire(page.out.mode, board.in.mode)`, `.wire(page.out.mode, board.in.mode)\n    .wire(page.out.glass, board.in.glass)`),
  files: {
    "pins.dialect.js": (t) => t.replace(`mode: { seam: "Event<{ value: 'soft' | 'hard' }>", note: "the mode" },`, `mode: { seam: "Event<{ value: 'soft' | 'hard' }>", note: "the mode" },\n      glass: { seam: "Event<{ value: 'BK7' | 'SF11' }>", note: "a glass" },`),
    "pins.runtime.js": (t) => t.replace("mode: 8 }", "mode: 8, glass: 8 }"),
  },
};

test("finding 3: a bound select, radio or text input is judged by the values it can send, not by their type alone (a lens's glass picker)", async () => {
  await takenBoth({ ...picker, markup: `<select id="x-a" wb-control="glass" value="SF11"><option value="BK7">BK7</option><option value="SF11">SF11</option><option value="" disabled="disabled">choose</option></select>`, person: { "x-a": { value: "SF11" } } });
  await takenBoth({ ...picker, markup: `<input id="x-a" type="radio" name="g" value="SF11" wb-control="glass"/>` });
  await refusedBoth({ ...picker, markup: `<select id="x-a" wb-control="glass" value="F2"><option value="BK7">BK7</option><option value="F2">F2</option></select>`, person: { "x-a": { value: "F2" } } }, /^W009 .*<select wb-control="glass"> can send \{"value":"F2"\}, which the host refuses: N012 .*'value' is "F2"/, /N012 .*'value' is "F2"/);
  await refusedBoth({ ...picker, markup: `<input id="x-a" type="radio" name="g" value="F2" wb-control="glass"/>` }, /^W009 .*<input type="radio" wb-control="glass"> can send/, /N012/);
  await refusedBoth({ ...picker, markup: `<input id="x-a" type="text" maxlength="4" wb-control="glass" value="BK7"/>`, person: { "x-a": { value: "BK" } } }, /^W009 .*<input type="text" wb-control="glass"> can send \{"value":""\}/, /N012 .*'value' is "BK"/);
  // a text Control: a select's option and a radio's value longer than its max of 24
  const long = "a".repeat(40);
  await refusedBoth({ markup: `<select id="x-a" wb-control="title" value="a"><option value="a">a</option><option value="${long}">long</option></select>`, person: { "x-a": { value: long } } }, /^W009 .*<select wb-control="title"> can send \{"value":"a{40}"\}.*N012 .*40 characters/, /N012 .*40 characters/);
  await refusedBoth({ markup: `<input id="x-a" type="radio" value="${long}" wb-control="title"/>` }, /^W009 .*40 characters/, /N012 .*40 characters/);
});

// Found by the review of 15c2e8a (local/w009-verify/states1.mjs, M1): the single select's states were all a
// <select multiple> was judged at, and a person can leave one with nothing chosen.
test("a select with multiple is also judged with nothing chosen: its value is then the empty text, which a choice refuses", async () => {
  const none = { "x-a": { value: "" } };
  await refusedBoth({ markup: `<select id="x-a" multiple="multiple" wb-control="mode"><option value="soft">s</option><option value="hard">h</option></select>`, person: none }, /^W009 .*<select wb-control="mode"> can send \{"value":""\}, which the host refuses: N012 .*'value' is ""/, /N012 .*'value' is ""/);
  // what must still pass: the same options in a single select, and a multiple one whose Control takes the empty text
  await takenBoth({ markup: `<select id="x-a" wb-control="mode" value="hard"><option value="soft">s</option><option value="hard">h</option></select>`, person: { "x-a": { value: "hard" } } });
  await takenBoth({ markup: `<select id="x-a" multiple="multiple" wb-control="title"><option value="a">a</option></select>`, person: none });
});

// The fixture's grammar takes a number param with a min and a max only, so a param with options is judged here on the
// host's event checks themselves (element-events.js), with the seams a session gives them stood in: the run's check
// of a param input is kit/define's misfit against the record in force.
test("finding 3: an input bound to a param with options is held to them", () => {
  const params = { shade: { value: "a", options: ["a", "b"] }, steps: { value: 2, options: [1, 2, 4] } };
  const events = createElementEvents({
    shown: () => "lens", controls: () => [], control: () => [], setParam: () => [], build: () => ({}), logRebuild: () => {}, commit: () => {}, refused: () => {},
    writeProblem: () => null,
    declares: (part, name) => Object.hasOwn(params, name),
    paramProblem: (part, name, value) => { const bad = misfit(value, params[name]); return bad ? { code: "N008", message: `${part}.$.${name} ${bad}` } : null; },
  });
  const judge = (type, detail) => events.judge(type, detail, "lens", "bench");
  const check = (markup) => checkRender({ view: "lens.view.bench", render: () => markup, snapshots: [{ T: 0, grips: [] }], declared: { grips: [], controls: {}, params: Object.keys(params), judge } }).map((d) => `${d.code} ${d.message}`);
  assert.deepEqual(check(`<div><select wb-param="shade" value="b"><option value="a">a</option><option value="b">b</option></select><input type="radio" value="a" wb-edit="param.shade"/><input type="range" min="1" max="2" wb-param="steps"/></div>`), []);
  const select = check(`<select wb-param="shade" value="c"><option value="a">a</option><option value="c">c</option></select>`);
  assert.equal(select.length, 1);
  assert.match(select[0], /^W009 lens\.view\.bench: <select wb-param="shade"> can send "c", which the host refuses: N008 lens\.\$\.shade takes one of "a", "b", not "c"$/);
  assert.match(check(`<input type="text" wb-edit="param.shade"/>`)[0], /^W009 .*<input type="text" wb-edit="param\.shade"> can send "", which the host refuses: N008 .*\(and 1 more of the 2 values it can send\)/);
  assert.match(check(`<input type="radio" value="zz" wb-param="shade"/>`)[0], /^W009 .*can send "zz"/);
  // a param that plays and cannot be written back refuses its commit and takes its preview: the judge says both, as the event does
  const stuck = createElementEvents({
    shown: () => "lens", controls: () => [], control: () => [], setParam: () => [], build: () => ({}), logRebuild: () => {}, commit: () => {}, refused: () => {},
    writeProblem: (part, to) => (to === "param.shade" ? { code: "H011", message: "the param is declared in a loop" } : null),
    declares: (part, name) => Object.hasOwn(params, name),
    paramProblem: () => null,
  });
  for (const phase of ["preview", "commit"]) {
    const detail = { param: "shade", value: "b", phase };
    assert.deepEqual(stuck.judge("wb-param", detail, "lens", "bench"), stuck.handle("wb-param", detail, "lens", "bench"), phase);
  }
  assert.deepEqual(stuck.judge("wb-param", { param: "shade", value: "b", phase: "commit" }, "lens").map((d) => d.code), ["H011"]);
  assert.deepEqual(stuck.judge("wb-edit", { to: "param.shade", value: "b", phase: "preview" }, "lens"), []);
  assert.deepEqual(stuck.judge("wb-param", { param: "nope", value: "b" }, "lens").map((d) => d.code), ["H011"], "a param the Program does not declare");
  assert.deepEqual(stuck.judge("wb-param", { param: "shade", value: null }, "lens").map((d) => d.code), ["N008"], "no param value at all");
  assert.throws(() => createElementEvents({ shown: () => "lens", controls: () => [], declares: () => true, writeProblem: () => null }).judge("wb-param", { param: "shade", value: "b" }, "lens"), /paramProblem/, "a judge with no seam to ask does not pass the event");
  // a number param with options: a range input sends every step between its ends, and 3 is none of them
  assert.match(check(`<input type="range" min="1" max="4" wb-param="steps"/>`)[0], /^W009 .*<input type="range" wb-param="steps"> can send 3, which the host refuses: N008 .*takes one of 1, 2, 4, not 3$/);
  assert.match(check(`<input type="number" min="1" max="4" wb-param="steps"/>`)[0], /^W009 .*can send 1\.5/, "a number input takes whatever is typed");
});

// an FM voice's per-operator level: one keyed Control, each operator's instance with its own range
const operators = {
  ui: (t) => t.replace(`mode: { kind: "choice"`, `level: { kind: "number", min: 0, max: 1, value: 0, label: "Level", each: () => [{ key: "carrier", label: "Carrier", max: 0.5 }, { key: "ratio", label: "Ratio" }, { key: "modulator", label: "Modulator", max: 2 }] },\n    mode: { kind: "choice"`),
  glue: (t) => t.replace(`.wire(page.out.mode, board.in.mode)`, `.wire(page.out.mode, board.in.mode)\n    .wire(page.out.level, board.in.level)`),
  files: {
    "pins.dialect.js": (t) => t.replace(`mode: { seam: "Event<{ value: 'soft' | 'hard' }>", note: "the mode" },`, `mode: { seam: "Event<{ value: 'soft' | 'hard' }>", note: "the mode" },\n      level: { seam: "Event<{ key: str, value: f64 }>", note: "an operator's level" },`),
    "pins.runtime.js": (t) => t.replace("mode: 8 }", "mode: 8, level: 8 }"),
  },
};

test("finding 4: a keyed Control is judged by the instance its key names: that instance's range, and a key some instance has (an FM voice's per-operator level)", async () => {
  await takenBoth({ ...operators, markup: `<button id="x-a" wb-control="level" wb-value='{"key": "ratio", "value": 0.7}'>q</button>` });
  await refusedBoth({ ...operators, markup: `<button id="x-a" wb-control="level" wb-value='{"key": "carrier", "value": 0.7}'>q</button>` }, /^W009 .*N012 .*level \[carrier\].*above the maximum 0\.5/, /N012 .*above the maximum 0\.5/);
  await refusedBoth({ ...operators, markup: `<button id="x-a" wb-control="level" wb-value='{"key": "ratio", "value": 999}'>q</button>` }, /^W009 .*above the maximum 1/, /N012/);
  await refusedBoth({ ...operators, markup: `<button id="x-a" wb-control="level" wb-value='{"key": "nope", "value": 0.2}'>q</button>` }, /^W009 .*has no instance 'nope'/, /no instance 'nope'/);
  await refusedBoth({ ...operators, markup: `<input id="x-a" type="range" min="0" max="1" step="0.1" wb-control="level" wb-value='{"key": "carrier"}'/>`, person: { "x-a": { value: "0.9" } } }, /^W009 .*<input type="range" wb-control="level"> can send \{"key":"carrier","value":0\.6\}.*above the maximum 0\.5.* \(and 4 more of the 11 values it can send\)$/, /N012 .*above the maximum 0\.5/);
  await refusedBoth({ ...operators, markup: `<input id="x-a" type="range" min="0" max="1" wb-control="level" wb-value='{"key": "nope"}'/>`, person: { "x-a": { value: "0.2" } } }, /^W009 .*no instance 'nope'/, /no instance 'nope'/);
  await refusedBoth({ ...operators, markup: `<input id="x-a" type="range" min="0" max="1" wb-control="level"/>`, person: { "x-a": { value: "0.2" } } }, /^W009 /, /N012/);
});

test("a false refusal no more: a keyed instance's own wider range on its bound input, which the host takes", async () => {
  const r = await takenBoth({ ...operators, markup: `<input id="x-a" type="range" min="0" max="2" step="0.5" wb-control="level" wb-value='{"key": "modulator"}'/>`, person: { "x-a": { value: "1.5" } } });
  assert.deepEqual(r.host[0].detail.value, { key: "modulator", value: 1.5 });
});

// a part-local Control: no Event input of its name, and a `to`
const local = { ui: (t) => t.replace(`mode: { kind: "choice"`, `own: { kind: "number", min: 0, max: 10, value: 1, to: "param.tilt", label: "Own" },\n    mode: { kind: "choice"`) };

test("finding 5: a part-local Control's record is judged by its seam as well as its range", async () => {
  await takenBoth({ ...local, markup: `<input id="x-a" type="number" min="0" max="10" wb-control="own"/>`, person: { "x-a": { value: "4" } } });
  await refusedBoth({ ...local, markup: `<button id="x-a" wb-control="own" wb-value='{"value": 11}'>q</button>` }, /^W009 .*above the maximum 10/, /N012/);
  await refusedBoth({ ...local, markup: `<button id="x-a" wb-control="own" wb-value='{"value": "loud"}'>q</button>` }, /^W009 .*N012 .*'value' is "loud", not a f64/, /N012 .*'value' is "loud"/);
  await refusedBoth({ ...local, markup: `<button id="x-a" wb-control="own" wb-value='{}'>q</button>` }, /^W009 .*'value' is missing/, /N012/);
  await refusedBoth({ ...local, markup: `<select id="x-a" wb-control="own" value="5"><option value="5">5</option></select>`, person: { "x-a": { value: "5" } } }, /^W009 .*<select wb-control="own"> can send \{"value":"5"\}/, /N012 .*'value' is "5"/);
  await refusedBoth({ ...local, markup: `<input id="x-a" type="checkbox" wb-control="own"/>`, person: { "x-a": { checked: true } } }, /^W009 .*can send \{"value":true\}/, /N012/);
});

test("finding 6: maxlength is read as a browser reads it: empty or negative is no limit", async () => {
  const typed = { "x-a": { value: "b".repeat(40) } };
  await refusedBoth({ markup: `<input id="x-a" type="text" maxlength="" wb-control="title"/>`, person: typed }, /^W009 .*<input type="text" wb-control="title"> can send \{"value":a text of \d+ characters\}/, /N012 .*40 characters/);
  await refusedBoth({ markup: `<input id="x-a" type="text" maxlength="-1" wb-control="title"/>`, person: typed }, /^W009 /, /N012/);
  await refusedBoth({ markup: `<input id="x-a" type="text" maxlength="25" wb-control="title"/>`, person: { "x-a": { value: "b".repeat(25) } } }, /^W009 .*25 characters/, /N012 .*25 characters/);
  await takenBoth({ markup: `<textarea id="x-a" maxlength="24" wb-control="title"/>`, person: { "x-a": { value: "b".repeat(24) } } });
});

test("finding 7: a Control the part declares that no wire carries to the part is refused, from the composed record's viewControls", async () => {
  const unwired = (t) => t.replace(`.wire(page.out.mode, board.in.mode)\n`, "");
  const r = await refusedBoth({ glue: unwired, markup: `<button id="x-a" wb-control="mode" wb-value='{"value": "hard"}'>q</button>` }, /^W009 .*<button wb-control="mode"> sends \{"value":"hard"\}, which the host refuses: N013 .*no wire carries it to board/, /N013 .*no wire carries/);
  assert.ok(r.check.some((d) => /^W009 .*<select wb-control="mode"> can send/.test(d)), "the fixture's own select on it too");
});

test("false refusals no more: a date input needs no maxlength, and a min the browser reads as none is the shell's to hold", async () => {
  await takenBoth({ markup: `<input id="x-a" type="date" wb-control="title"/>`, person: { "x-a": { value: "2026-11-29" } } });
  await takenBoth({ markup: `<input id="x-a" type="range" min=" " max="40" wb-param="tilt"/>`, person: { "x-a": { value: "-90" } } });
});

test("what was sound stays sound: a click and a bound input outside the range, a type the field does not take", async () => {
  await refusedBoth({ markup: `<button id="x-a" wb-control="gain" wb-value='{"value": 999}'>q</button>` }, /^W009 .*above the maximum 1/, /N012/);
  await refusedBoth({ markup: `<select id="x-a" wb-control="gain" value="0.5"><option value="0.5">h</option></select>` }, /^W009 .*'value' is "0\.5", not a f64/, /N012/);
  await refusedBoth({ markup: `<input id="x-a" type="number" min="-40" max="50" wb-param="tilt"/>`, person: { "x-a": { value: "50" } } }, /^W009 .*can send 50, which the host refuses: N008/, /N008/);
  await refusedBoth({ markup: `<button id="x-a" wb-param="tilt" wb-value='{"a": 1}'>q</button>` }, /^W009 .*N008/, /N008/);
  await takenBoth({ markup: `<input id="x-a" type="number" min="-40" max="40" wb-param="tilt"/>`, person: { "x-a": { value: "12.5" } } });
});

test("a check that throws at load is listed (W010), never swallowed: a view nobody could check does not read as one that passed", async () => {
  const loaded = await loadWorkbench({ packages: PACKAGES, glue: { path: RENDER_FIXTURE.glue, text: GLUE } }, env);
  // a composed record with no viewControls is one no view can be judged against: every wb-control is then N013
  const found = await renderDiagnostics({ ...loaded, composed: { ...loaded.composed, viewControls: undefined } }, env.importUrl);
  assert.ok(found.some((d) => d.code === "W009" && /N013/.test(d.message)), found.map((d) => `${d.code} ${d.message}`).join("\n"));
  // and a judge that throws (here a table that cannot be read): the view is listed, not passed
  const table = new Proxy(loaded.composed.viewControls, { getOwnPropertyDescriptor() { throw new Error("the record cannot say"); } });
  const judgeless = { ...loaded, composed: { ...loaded.composed, viewControls: table } };
  const threw = await renderDiagnostics(judgeless, env.importUrl);
  const listed = threw.filter((d) => d.code === "W010");
  assert.deepEqual(listed.map((d) => d.view.key), ["board.view.panel"], "once for the view whose gestures could not be judged, however many frames");
  assert.match(listed[0].message, /board\.view\.panel could not be checked: the render check threw: the record cannot say/);
  assert.match(listed[0].fix, /fault in the kit or the host/);
});

test("the judge has no effect: asking it logs nothing, plays nothing and changes no state", async () => {
  const loaded = await loadWorkbench({ packages: PACKAGES, glue: { path: RENDER_FIXTURE.glue, text: GLUE } }, env);
  const h = headless();
  const commits = [];
  const session = createSession(loaded, { context: h.context, requestFrame: h.requestFrame, onCommit: (c) => commits.push(c) });
  session.page.unlock?.(); session.start(); h.frames(3);
  const inputs = () => session.page.run.log.inputs.filter((e) => e.kind !== "frame").length;
  const before = [inputs(), JSON.stringify(session.page.run.state("board")), JSON.stringify(session.page.run.params("board"))];
  assert.deepEqual(session.viewJudge("board", "wb-control", { control: "gain", value: { value: 0.9 }, phase: "commit", time: 0 }, "panel"), []);
  assert.deepEqual(session.viewJudge("board", "wb-param", { param: "tilt", value: 12, phase: "commit" }, "panel"), []);
  assert.deepEqual(session.viewJudge("board", "wb-edit", { to: session.page.run.state("board").pins[0].at, value: [1, 2], phase: "commit" }, "panel"), []);
  assert.deepEqual(session.viewJudge("board", "wb-control", { control: "gain", value: { value: 9 }, phase: "commit" }, "panel").map((d) => d.code), ["N012"]);
  assert.deepEqual(session.viewJudge("board", "wb-param", { param: "tilt", value: 999, phase: "preview" }, "panel").map((d) => d.code), ["N008"]);
  assert.deepEqual(session.viewJudge("nobody", "wb-param", { param: "tilt", value: 1 }).map((d) => d.code), ["N013"]);
  h.frames(3);
  assert.deepEqual([inputs(), JSON.stringify(session.page.run.state("board")), JSON.stringify(session.page.run.params("board"))], before);
  assert.deepEqual(commits, []);
  // and its answer is the host's own: the same refusal the event gets (the instant aside: an event is stamped from its own time)
  const instant = (ds) => ds.map((d) => ({ ...d, message: d.message.replace(/ at [\d/]+ /, " at <T> ") }));
  const event = session.viewEvent("board", "wb-control", { control: "gain", value: { value: 9 }, phase: "commit", time: 0 }, "panel");
  assert.equal(event.length, 1);
  assert.deepEqual(instant(session.viewJudge("board", "wb-control", { control: "gain", value: { value: 9 }, phase: "commit", time: 0 }, "panel")), instant(event));
  const param = session.viewEvent("board", "wb-param", { param: "tilt", value: 999, phase: "commit" }, "panel");
  assert.deepEqual(session.viewJudge("board", "wb-param", { param: "tilt", value: 999, phase: "commit" }, "panel").map((d) => d.code), param.map((d) => d.code));
  session.stop();
});
