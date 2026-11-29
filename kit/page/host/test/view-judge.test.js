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
import { loadWorkbench, loadPreset, reloadText } from "../load.js";
import { createEditor, rebuildWith, diagnosticsAfter } from "../editor.js";
import { loadRenders, headless, renderDiagnostics, renderViews, checkView } from "../view-check.js";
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

// issues j1ANbZ and kyX0WI: a param build-time code reads. The judge asks the run what it would refuse (kit/run's
// run.refusal) instead of reading the rule beside it, so the two cannot answer differently, and the run refuses a
// value that fits the declaration and does not build (N017) before it is logged. The preset is a particle fountain
// (the draw trial's particles package, no founding example) whose `cap`, the most particles alive, is read at build
// time: its declaration allows -10..100000, and the Program builds only with a whole number from 1 to 10000.
const PARTICLES = fileURLToPath(new URL("../../../../scripts/draw-trial/massaged/2026-11-26-compose/particles", import.meta.url));
async function fountain() {
  const particles = await plant(readPackageDir(PARTICLES), "examples/01.js", (t) => t.replace(`.param("wind", { value: 0, min: -100, max: 100 })`, `.param("wind", { value: 0, min: -100, max: 100 })\n  .param("cap", { value: 500, min: -10, max: 100000 })`).replace(".maxParticles(500)", ".maxParticles($.cap)"));
  const loaded = await loadPreset({ packages: { particles }, package: "particles", example: "examples/01.js" }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`), []);
  return loaded;
}
/** One param event of the fountain on a fresh session: the judge's codes, the event's, and whether each left the run as it was. */
function judgedAndSent(loaded, options, detail) {
  const h = headless();
  const staged = [], problems = [], commits = [];
  const session = createSession(loaded, { context: h.context, requestFrame: h.requestFrame, onStage: (ds) => staged.push(...ds), onProblem: (m) => problems.push(m), onCommit: (c) => commits.push(c), ...options });
  session.page.unlock?.(); session.start(); h.frames(3);
  const run = session.page.run;
  const part = loaded.composed.parts.find((p) => p.name !== "page" && p.layer === undefined).name;
  const whole = () => JSON.stringify({ log: run.log.inputs.filter((e) => e.kind !== "frame"), hashes: run.hashes, builds: run.builds, params: run.params(part), state: run.state(part), record: session.recordOf(part), diagnostics: run.diagnostics, T: run.seconds });
  const before = whole();
  const judged = session.viewJudge(part, "wb-param", detail).map((d) => d.code);
  const judgeChanged = whole() !== before;
  const pageBefore = new Set(session.page.diagnostics ?? []);
  let sent;
  try { sent = session.viewEvent(part, "wb-param", detail).map((d) => d.code); } catch (e) { sent = [`THREW ${e.message}`]; }
  const eventChanged = whole() !== before;
  h.frames(2);
  const later = [...staged.map((d) => d.code), ...problems, ...(session.page.diagnostics ?? []).filter((d) => !pageBefore.has(d) && d.severity === "error").map((d) => d.code)];
  const out = { judged, sent, later, judgeChanged, eventChanged, cap: run.params(part).cap, commits: commits.length };
  session.stop();
  return out;
}

test("a build-time param: the judge and the event agree on a value that builds, one the Program refuses (N017), one outside the declaration (N008), and a run-time param", async () => {
  const loaded = await fountain();
  const cases = [
    [{ param: "cap", value: 300, phase: "commit" }, []], [{ param: "cap", value: 300, phase: "preview" }, []],
    [{ param: "cap", value: 0, phase: "commit" }, ["N017"]], [{ param: "cap", value: -5, phase: "commit" }, ["N017"]], [{ param: "cap", value: 2.5, phase: "preview" }, ["N017"]],
    [{ param: "cap", value: 1e6, phase: "commit" }, ["N008"]], [{ param: "rate", value: 100, phase: "commit" }, []],
  ];
  for (const [detail, codes] of cases) {
    const r = judgedAndSent(loaded, {}, detail);
    const at = JSON.stringify(detail);
    assert.deepEqual(r.sent, codes, `the event: ${at}`);
    assert.deepEqual(r.judged, r.sent, `the judge answers as the event does: ${at}`);
    assert.equal(r.judgeChanged, false, `asking changes nothing of the run: ${at}`);
    assert.deepEqual(r.later, [], `nothing is said later: ${at}`);
    if (codes.length) {
      assert.equal(r.eventChanged, false, `a refused input leaves the run as it was (its log, hashes, build events, params, state and record): ${at}`);
      assert.equal(r.cap, 500, at);
      assert.equal(r.commits, 0, at);
    } else if (detail.param === "cap") assert.equal(r.cap, 300, at);
  }
});

test("a build-time param with no build: the judge and the event both answer N010, whichever way the host came to have none", async () => {
  const loaded = await fountain();
  for (const [name, l, options] of [["a workbench with no rebuild", { ...loaded, rebuild: null }, {}], ["a host that passes run: { build: undefined } beside a rebuild", loaded, { run: { build: undefined } }]]) {
    for (const phase of ["commit", "preview"]) {
      const r = judgedAndSent(l, options, { param: "cap", value: 300, phase });
      assert.deepEqual(r.sent, ["N010"], `${name}, ${phase}`);
      assert.deepEqual(r.judged, ["N010"], `${name}, ${phase}: the judge asks the run, which reads its own options`);
      assert.equal(r.judgeChanged || r.eventChanged, false, name);
      assert.equal(r.cap, 500, name);
    }
    // what must still work: a param only run-time code reads
    const rate = judgedAndSent(l, options, { param: "rate", value: 100, phase: "commit" });
    assert.deepEqual([rate.judged, rate.sent], [[], []], name);
  }
});

// issue 04M7fS: W009 reads the record (a param's declared range), which a new text changes, so a text built again is
// checked again. Until then the check ran only when a workbench or a preset loaded, on the reason that "the views'
// code did not change": the same panel is clean while the text declares tilt -40..40 and W009 once it declares -40..10.
const NARROW = (t) => t.replace(`.param("tilt", { value: 0, min: -40, max: 40 })`, `.param("tilt", { value: 0, min: -40, max: 10 })`);
const wCodes = (loaded) => loaded.diagnostics.filter((d) => /^W/.test(d.code)).map((d) => `${d.code} ${d.message}`);

test("a text built again is checked again: the same view is clean under one declared range and W009 under another", async () => {
  const loaded = await loadWorkbench({ packages: PACKAGES, glue: { path: RENDER_FIXTURE.glue, text: GLUE } }, env);
  assert.deepEqual(wCodes(loaded), []);
  const narrow = await reloadText(loaded, NARROW(GLUE), env);
  assert.ok(narrow.composed, "the edited text builds");
  assert.equal(wCodes(narrow).length, 1, wCodes(narrow).join("\n"));
  assert.match(wCodes(narrow)[0], /^W009 board\.view\.panel: <input type="number" wb-param="tilt"> can send 40, which the host refuses: N008 .*inside -40\.\.10, not 40/);
  assert.equal(narrow.diagnostics.find((d) => d.code === "W009").file, "pins-panel.js", "listed as a load lists it: under the view's package, in its render file");
  // and back: the text that fits the view again is clean again
  assert.deepEqual(wCodes(await reloadText(narrow, GLUE, env)), []);
  // a text that does not build is not checked (there is nothing to run), and says only why it did not build
  const broken = await reloadText(loaded, GLUE.replace("compose(", "composeX("), env);
  assert.equal(broken.composed, null);
  assert.deepEqual(wCodes(broken), []);
});

test("a text put in force in place replaces the render check's diagnostics of the load: none stays that the new text cured, none is missing that it caused", async () => {
  const loaded = await loadWorkbench({ packages: PACKAGES, glue: { path: RENDER_FIXTURE.glue, text: GLUE } }, env);
  const h = headless();
  const current = { loaded, session: createSession(loaded, { context: h.context, requestFrame: h.requestFrame, onCommit: () => {} }) };
  current.session.start(); h.frames(3);
  const remounts = [], installed = [];
  const editor = createEditor({
    text: loaded.source, recordOf: (part) => current.session.recordOf(part),
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: (next, why) => { remounts.push(why); current.loaded = next; }, installed: (next) => { installed.push(next); current.loaded.diagnostics = diagnosticsAfter(current.loaded, next); } }),
  });
  // a diagnostic of the load that is not the render check's stays through every reload
  const kept = { code: "K000", severity: "warning", message: "a package's own" };
  loaded.diagnostics.push(kept);
  assert.equal((await editor.apply(NARROW(GLUE))).ok, true);
  assert.deepEqual([installed.length, remounts.length], [1, 0], "put in force in place");
  assert.equal(current.session.recordOf("board").params.tilt.max, 10);
  assert.deepEqual(wCodes(current.loaded).map((m) => m.slice(0, 4)), ["W009"], "the new text's W009 is listed");
  assert.ok(current.loaded.diagnostics.includes(kept));
  assert.equal((await editor.undo()).ok, true);
  assert.deepEqual(wCodes(current.loaded), [], "and gone once the text fits the view again");
  assert.ok(current.loaded.diagnostics.includes(kept));
  assert.equal(installed.length, 2);
  // a text that runs as a new run is the remount's to list: installed is not called for it
  assert.equal((await editor.apply(GLUE.replace("offset: [195, 62]", "offset: [100, 62]"))).ok, true);
  assert.deepEqual([installed.length, remounts.length], [2, 1]);
  current.session.stop();
});

// issue 04M7fS: three mutations of the judge path survived the suite.
test("the judge asks about the phase the event has: a Control's commit is not judged as its preview, and an argument's preview is not built", () => {
  const asked = [], built = [];
  const seams = {
    shown: () => "lens", controls: () => [{ name: "focus" }], declares: () => true, writeProblem: () => null, setParam: () => [], commit: () => {}, refused: () => {}, logRebuild: () => {},
    // a Control whose commit the page refuses and whose preview it takes (one that writes back to an argument, on a page with no build)
    controlProblem: (name, record, event) => { asked.push(event.phase); return event.phase === "commit" ? new Error("H011 a commit no build can check") : null; },
    control: (name, record, event) => { if (event.phase === "commit") throw new Error("H011 a commit no build can check"); return []; },
    build: (part, to, value) => { built.push([to, value]); if (value === "far") throw new Error("the Grammar refuses it"); return {}; },
    paramProblem: () => null,
  };
  const events = createElementEvents(seams);
  for (const phase of ["commit", "preview", undefined]) {
    const detail = { control: "focus", value: { value: 1 }, ...(phase ? { phase } : {}) };
    assert.deepEqual(events.judge("wb-control", detail).map((d) => d.code), events.handle("wb-control", detail).map((d) => d.code), `the judge answers as the event does: ${phase}`);
  }
  assert.deepEqual(asked, ["commit", "preview", "commit"], "no phase is a commit");
  assert.deepEqual(events.judge("wb-control", { control: "focus", value: { value: 1 }, phase: "commit" }).map((d) => d.code), ["H011"]);
  assert.deepEqual(events.judge("wb-control", { control: "focus", value: { value: 1 }, phase: "preview" }), []);
  // an argument: its commit is built to be judged, as the event builds it; its preview is only queued, so it is not built
  assert.deepEqual(events.judge("wb-edit", { to: "arg.lens.surface:0", value: "far", phase: "preview" }), []);
  assert.deepEqual(built, [], "judging a preview builds nothing");
  assert.deepEqual(events.handle("wb-edit", { to: "arg.lens.surface:0", value: "far", phase: "preview" }), [], "as the event takes it, and builds it only at the next frame");
  assert.deepEqual(built, []);
  assert.deepEqual(events.judge("wb-edit", { to: "arg.lens.surface:0", value: "far", phase: "commit" }).map((d) => d.code), ["H012"]);
  assert.equal(built.length, 1);
});

test("the load check sends nothing: checking a view on a live session leaves its run as it was", async () => {
  const loaded = await loadWorkbench({ packages: PACKAGES, glue: { path: RENDER_FIXTURE.glue, text: GLUE } }, env);
  const { renders } = await loadRenders(loaded, env.importUrl);
  const h = headless();
  const commits = [];
  const session = createSession(loaded, { context: h.context, requestFrame: h.requestFrame, onCommit: (c) => commits.push(c) });
  session.page.unlock?.(); session.start(); h.frames(3);
  const run = session.page.run;
  const whole = () => JSON.stringify({ log: run.log.inputs, hashes: run.hashes, builds: run.builds, params: run.params("board"), state: run.state("board"), T: run.seconds });
  const before = whole();
  const views = renderViews(loaded);
  assert.ok(views.length >= 2, "the fixture has render views to check");
  for (const v of views) {
    const snapshot = session.viewSnapshot(v.part, v.view);
    assert.deepEqual(checkView(session, v, renders[v.key], snapshot), [], v.key);
  }
  assert.equal(whole(), before, "the panel's Mute button, its inputs and the board's handles were judged, not sent");
  assert.deepEqual(commits, []);
  session.stop();
});
