// A panel on a page, with a stand-in DOM: layout, solve, draw, redraw, and what a person's presses and drags send.
// The element (panel-shell.js) only wires a real DOM to this. The panels are a diagnostics list and a survey's tally.
import { test } from "node:test";
import assert from "node:assert/strict";
import { ui, solve } from "../../panel/index.js";
import { createPanelView } from "../panel-live.js";
import { fakeDocument } from "../fixtures/fake-dom.js";

/** @param {(snapshot: any, ui: any) => any} layout */
function mount(layout, { width = 200, height = 120, outside = /** @type {((from: any, to: { x: number, y: number }) => boolean) | undefined} */ (undefined) } = {}) {
  const doc = fakeDocument();
  const host = doc.createElementNS("http://www.w3.org/1999/xhtml", "wb-panel");
  Object.assign(host, { clientWidth: width, clientHeight: height });
  /** @type {Array<[string, any]>} */
  const sent = [];
  /** @type {Array<() => void>} */
  const later = [];
  const view = createPanelView({ host, doc, layout, send: (type, detail) => sent.push([type, detail]), later: (fn) => later.push(fn), ...(outside ? { outside } : {}) });
  return { doc, host, view, sent, settle: () => { later.splice(0).forEach((fn) => fn()); } };
}
/** An element and every element under it. */
const all = (/** @type {any} */ el) => [el, ...el.childNodes.filter((/** @type {any} */ c) => c.nodeType === 1).flatMap(all)];
const css = (/** @type {any} */ el) => String(el.getAttribute("style"));
/** The line element showing `text`. @param {any} host @param {string} text */
const line = (host, text) => all(host).find((e) => e.localName === "span" && e.textContent === text);
const input = (/** @type {any} */ host) => all(host).find((e) => e.localName === "input");

const TALLY = (/** @type {any} */ { state }, /** @type {any} */ ui) => ui.col({ pad: 8 }, ui.text(state.title, { bold: true }), ui.piece.field("found", String(state.found)));

test("boxes are drawn at the sizes the solver gives for the cell, and solved again when the cell changes", () => {
  const { host, view } = mount(TALLY);
  view.snapshot({ state: { title: "Survey", found: 3 } });
  const at = (/** @type {number} */ width) => solve(TALLY({ state: { title: "Survey", found: 3 } }, ui), { width, height: 120 }).root;
  assert.ok(css(host.childNodes[0]).includes(`width:${at(200).w}px`));
  const title = line(host, "Survey");
  host.clientWidth = 320;
  view.resize();
  assert.ok(css(host.childNodes[0]).includes("width:320px"));
  assert.equal(line(host, "Survey"), title, "the same element");
});

test("with no size yet nothing is drawn, and the size's arrival draws the last snapshot", () => {
  const { host, view } = mount(TALLY, { width: 0, height: 0 });
  view.snapshot({ state: { title: "Survey", found: 3 } });
  assert.equal(host.childNodes.length, 0);
  Object.assign(host, { clientWidth: 200, clientHeight: 100 });
  view.resize();
  assert.ok(line(host, "3"));
});

test("a layout that fails on a snapshot throws what to say and what to do, with or without a size", () => {
  const bad = /** @type {Array<[(s: any, ui: any) => any, RegExp]>} */ ([
    [() => { throw new Error("no state"); }, /its layout threw: no state/],
    [() => "<p/>", /its layout returned a string, not a ui node/],
    [() => null, /its layout returned null/],
    [(_, ui) => ui.col({}, ui.text("x", { color: "#fff" })), /col\/text\[0\].*color/],
    // an act with `with` is a tool's send now and lays out; one without it is still a mistake
    [(_, ui) => ui.button("show", { send: { act: "reveal" } }), /a tool's act takes with/],
    [(_, ui) => ui.icon("x"), /ui has no icon/],
  ]);
  for (const size of [{ width: 100, height: 100 }, { width: 0, height: 0 }]) {
    for (const [layout, message] of bad) {
      const { view } = mount(layout, size);
      assert.throws(() => view.snapshot({}), (/** @type {any} */ e) => message.test(e.message) && typeof e.fix === "string" && e.fix.length > 0);
    }
  }
});

test("a snapshot that fails leaves nothing drawn to press, and a later sound one draws again", () => {
  const { host, view, sent } = mount((s, ui) => (s.ok ? ui.button("clear", { send: { param: "shown", value: "none" } }) : ui.text("x", { size: 3 })));
  view.snapshot({ ok: true });
  const button = line(host, "clear");
  assert.throws(() => view.snapshot({ ok: false }));
  view.click(button, 1);
  view.resize();
  assert.deepEqual(sent, []);
  assert.equal(host.childNodes.length, 0);
  view.snapshot({ ok: true });
  view.click(line(host, "clear"), 2);
  assert.equal(sent.length, 1);
});

const LIST = (/** @type {any} */ s, /** @type {any} */ ui) => ui.col({},
  ui.row({ key: "r", send: { edit: "arg.site.sample#0.worth", value: s.worth } },
    ui.text("first finding"),
    ui.button("mute", { send: { control: "mute", value: { value: [1, 2] } } }),
    ui.button("gone", { disabled: true, send: { param: "shown", value: "none" } }),
    ui.slider({ width: 40, min: 0, max: 1, value: 0, disabled: true })),
  ui.button("all", { send: { param: "shown", value: "all" } }),
  ui.row({}, ui.text("only words")));

test("a press anywhere in a box sends its send, and a child with its own sends that instead", () => {
  const { host, view, sent } = mount(LIST);
  view.snapshot({ worth: 5 });
  view.click(line(host, "first finding"), 10);
  view.click(line(host, "mute"), 11);
  view.click(line(host, "all"), 12);
  view.click(line(host, "only words"), 13);
  assert.deepEqual(sent, [
    ["wb-edit", { to: "arg.site.sample#0.worth", value: 5, phase: "commit" }],
    ["wb-control", { control: "mute", value: { value: [1, 2] }, phase: "commit", time: 11 }],
    ["wb-param", { param: "shown", value: "all", phase: "commit" }],
  ]);
});

test("a disabled node sends nothing, and neither does the box around it where it is pressed", () => {
  const { host, view, sent } = mount(LIST);
  view.snapshot({ worth: 5 });
  view.click(line(host, "gone"), 1);
  const slider = input(host);
  view.click(slider, 2);
  view.input(slider, "preview", 3);
  view.input(slider, "commit", 4);
  assert.deepEqual(sent, []);
});

test("what is sent is a copy: a host that keeps and changes it changes no later send", () => {
  const value = Object.freeze([1, 2]);
  const { host, view, sent } = mount((_, ui) => ui.button("mute", { send: { control: "mute", value: { value } } }));
  view.snapshot({});
  view.click(line(host, "mute"), 1);
  sent[0][1].value.value.push(3);
  view.click(line(host, "mute"), 2);
  assert.deepEqual(sent[1][1].value, { value: [1, 2] });
});

const GAIN = (/** @type {any} */ s, /** @type {any} */ ui) => ui.col({},
  ui.text(`gain ${s.gain}`),
  ui.slider({ min: 0, max: 10, step: 1, value: s.gain, send: { control: "gain", field: "level", value: { key: "a" } } }));

test("a slider previews while it moves and commits when let go, held to its own range", () => {
  const { host, view, sent } = mount(GAIN);
  view.snapshot({ gain: 2 });
  const slider = input(host);
  slider.value = "6";
  view.input(slider, "preview", 5);
  slider.value = "99";
  view.input(slider, "commit", 6);
  assert.deepEqual(sent, [
    ["wb-control", { control: "gain", value: { key: "a", level: 6 }, phase: "preview", time: 5 }],
    ["wb-control", { control: "gain", value: { key: "a", level: 10 }, phase: "commit", time: 6 }],
  ]);
});

test("a snapshot during a drag keeps the slider and the hand's value, and redraws the rest", () => {
  const { host, view, settle } = mount(GAIN);
  view.snapshot({ gain: 2 });
  const slider = input(host);
  slider.value = "6";
  view.input(slider, "preview", 1);
  view.snapshot({ gain: 3 });
  assert.equal(input(host), slider);
  assert.equal(slider.value, "6");
  assert.ok(line(host, "gain 3"));
  // let go with no change (a drag out and back, a cancelled pointer): it shows the snapshot's value again
  view.release();
  settle();
  assert.equal(slider.value, "3");
});

test("a focused slider keeps its value until the person leaves it", () => {
  const { host, view, settle, doc } = mount(GAIN);
  view.snapshot({ gain: 2 });
  const slider = input(host);
  /** @type {any} */ (doc).activeElement = slider;
  slider.value = "6";
  view.input(slider, "commit", 1);
  settle();
  view.snapshot({ gain: 4 });
  assert.equal(slider.value, "6");
  /** @type {any} */ (doc).activeElement = null;
  view.focusout(slider);
  settle();
  assert.equal(slider.value, "4");
});

const TABS = (/** @type {any} */ s, /** @type {any} */ ui) => ui.col({},
  s.note ? ui.text("a note") : null,
  ui.tabs({ labels: ["errors", "warnings"], height: "fill", send: { param: "shown", value: "all" } },
    ui.col({ key: "e", height: "fill", scroll: true }, ...Array.from({ length: 20 }, (_, i) => ui.text(`error ${i}`, { key: i }))),
    ui.col({ key: "w" }, ui.text("one warning"))));

test("a tab's press shows its child and sends nothing; the choice and each scroll position stay across snapshots", () => {
  const { host, view, sent } = mount(TABS);
  view.snapshot({});
  const scrolling = all(host).find((e) => /overflow-y:auto/.test(css(e)));
  scrolling.scrollTop = 40;
  const hidden = (/** @type {string} */ text) => { let e = line(host, text); while (e && e !== host) { if (/visibility:hidden/.test(css(e))) return true; e = e.parentNode; } return false; };
  assert.deepEqual([hidden("error 0"), hidden("one warning")], [false, true]);
  view.click(line(host, "warnings"), 1);
  view.snapshot({ note: true });
  assert.deepEqual([hidden("error 0"), hidden("one warning")], [true, false]);
  view.click(line(host, "errors"), 2);
  assert.deepEqual([hidden("error 0"), hidden("one warning")], [false, true]);
  assert.equal(all(host).find((e) => /overflow-y:auto/.test(css(e))), scrolling);
  assert.equal(scrolling.scrollTop, 40);
  assert.deepEqual(sent, []);
});

// A diagnostics list, with no grid and no header: what every scrolling box shares
const ERRORS = (/** @type {any} */ s, /** @type {any} */ ui) => ui.col({ height: "fill", send: { param: "shown", value: "all" } },
  ui.col({ height: "fill", scroll: true }, ...Array.from({ length: 20 }, (_, i) => ui.text(`error ${i} of ${s.n}`, { key: i }))));

test("a box scrolled past its end, as a trackpad can, gets nothing placed past its content", () => {
  const { host, view } = mount(ERRORS, { height: 100 });
  view.snapshot({ n: 1 });
  const box = all(host).find((e) => /overflow-y:auto/.test(css(e)));
  // 20 lines of 15 px in 100: 60 px past the end
  box.scrollTop = 200 + 60;
  view.snapshot({ n: 2 });
  const px = (/** @type {any} */ e, /** @type {string} */ name) => Number(css(e).match(new RegExp(`(?:^|;)${name}:([\\d.]+)px`))?.[1] ?? 0);
  // anything past it would make the box scroll further, and the next position further still
  assert.deepEqual(box.childNodes.filter((/** @type {any} */ e) => px(e, "top") + px(e, "height") > 300).map(css), []);
});

test("a press inside a scrolling box still reaches the box around it", () => {
  const { host, view, sent } = mount(ERRORS, { height: 100 });
  view.snapshot({ n: 1 });
  view.click(line(host, "error 3 of 1"), 1);
  assert.equal(sent.length, 1);
});

test("a pointer's click sends only for what the press began on", () => {
  const { host, view, sent } = mount((_, ui) => ui.col({},
    ui.row({ send: { param: "shown", value: "all" } },
      ui.slider({ width: 60, min: 0, max: 1, value: 0, send: { param: "gain" } }),
      ui.button("mute", { send: { param: "shown", value: "none" } }),
      ui.button("gone", { disabled: true }),
      ui.text("words"))));
  view.snapshot({});
  const row = line(host, "words").parentNode.parentNode;
  // a press that began on a slider, a button or a disabled box, let go elsewhere in the row: the browser clicks the row
  for (const began of [input(host), line(host, "mute"), line(host, "gone")]) {
    view.down(began);
    view.click(row, 1, 1);
  }
  assert.equal(sent.length, 0);
  // one that began on the row's words is the row's
  view.down(line(host, "words"));
  view.click(row, 2, 1);
  assert.deepEqual(sent.map((s) => s[1].value), ["all"]);
  // a key's click (no pointer count) is not held to a press that ended with no click
  view.down(input(host));
  view.click(line(host, "mute"), 3, 0);
  assert.deepEqual(sent.map((s) => s[1].value), ["all", "none"]);
});

test("a gridRow's cell keeps its element by its column, so an emptied cell hands it to no neighbor", () => {
  const { host, view, sent } = mount((s, ui) => ui.col({}, ui.grid({ columns: [60, 60] },
    ui.gridRow({},
      s.drop ? ui.button("drop", { send: { param: "shown", value: "none" } }) : null,
      ui.button("keep", { send: { param: "shown", value: "all" } })))));
  view.snapshot({ drop: true });
  const drop = line(host, "drop").parentNode;
  const keep = line(host, "keep").parentNode;
  view.snapshot({ drop: false });
  assert.equal(line(host, "keep").parentNode, keep);
  view.click(drop, 1);
  assert.deepEqual(sent, []);
});

test("a snapshot that draws the same changes nothing", () => {
  const { host, view, doc } = mount(TALLY);
  view.snapshot({ state: { title: "Survey", found: 3 } });
  const slot = host.childNodes[0];
  const made = doc.created;
  slot.setAttribute("style", "touched");
  view.snapshot({ state: { title: "Survey", found: 3 } });
  assert.equal(doc.created, made);
  assert.equal(css(slot), "touched");
});

test("a press on a box with an act sends wb-act with the action and its data, once a press", () => {
  const { host, view, sent } = mount((_, ui) => ui.col({ send: { act: "reveal", with: { file: "lesson.js", line: 4 } } }, ui.text("line 4")));
  view.snapshot({});
  view.click(line(host, "line 4"), 7);
  assert.deepEqual(sent, [["wb-act", { act: "reveal", with: { file: "lesson.js", line: 4 } }]]);
});

test("a slider released outside the panel is put back and sends no commit; one released inside commits", () => {
  const { host, view, sent, settle } = mount(GAIN, { outside: (_from, to) => to.x > 200 });
  view.snapshot({ gain: 2 });
  const slider = input(host);
  const at = (/** @type {number} */ x) => ({ pointerId: 1, button: 0, clientX: x, clientY: 0, timeStamp: x });
  const gesture = (/** @type {number} */ x) => {
    view.down(slider, at(10));
    slider.value = "6";
    view.input(slider, "preview", 5);
    view.release(at(x));
    view.input(slider, "commit", x);
    settle();
  };
  gesture(500);
  assert.deepEqual(sent.map(([, d]) => [d.value.level, d.phase, d.time]), [[6, "preview", 5], [2, "preview", 500]]);
  assert.equal(slider.value, "2");
  sent.length = 0;
  gesture(50);
  assert.deepEqual(sent.map(([, d]) => [d.value.level, d.phase]), [[6, "preview"], [6, "commit"]]);
});

test("a primary pointer of another type leaves a held slider held, and the snapshot does not take it back", () => {
  const { host, view, sent, settle } = mount(GAIN, { outside: (_from, to) => to.x > 200 });
  view.snapshot({ gain: 2 });
  const slider = input(host);
  view.down(slider, { pointerId: 5, pointerType: "touch", button: 0, clientX: 0, clientY: 0 });
  slider.value = "6";
  view.input(slider, "preview", 1);
  const mouse = { pointerId: 1, pointerType: "mouse", button: 0, clientX: 500, clientY: 0, timeStamp: 2 };
  view.forget(mouse);
  view.down(host, mouse);
  view.release({ ...mouse, type: "pointerup" });
  view.release({ ...mouse, type: "pointercancel" });
  settle();
  view.snapshot({ gain: 3 });
  assert.equal(slider.value, "6");
  view.release({ pointerId: 5, pointerType: "touch", type: "pointerup", clientX: 900, clientY: 0, timeStamp: 3 });
  assert.deepEqual(sent.map(([, d]) => d.value.level), [6, 2]);
  assert.equal(slider.value, "2");
});

test("a slider whose pointer was cancelled is not put back by a later release", () => {
  const { host, view, sent } = mount(GAIN, { outside: () => true });
  view.snapshot({ gain: 2 });
  const slider = input(host);
  view.down(slider, { pointerId: 5, pointerType: "touch", button: 0, clientX: 0, clientY: 0 });
  slider.value = "6";
  view.input(slider, "preview", 1);
  view.release({ pointerId: 5, pointerType: "touch", type: "pointercancel" });
  view.release({ pointerId: 5, pointerType: "touch", type: "pointerup", clientX: 900, clientY: 0, timeStamp: 3 });
  assert.deepEqual(sent.map(([, d]) => d.value.level), [6]);
});

test("a slider whose release was lost is forgotten at the next press: a later release writes nothing", () => {
  const { host, view, sent } = mount(GAIN, { outside: () => true });
  view.snapshot({ gain: 2 });
  const slider = input(host);
  view.down(slider, { pointerId: 1, button: 0, clientX: 0, clientY: 0 });
  slider.value = "6";
  view.input(slider, "preview", 1);
  view.forget();
  view.release({ pointerId: 1, clientX: 900, clientY: 0, timeStamp: 3 });
  assert.deepEqual(sent.map(([, d]) => d.value.level), [6]);
  assert.equal(slider.value, "6");
});
