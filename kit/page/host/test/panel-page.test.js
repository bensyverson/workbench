// @ts-nocheck: loaded workbenches are generated, which TypeScript cannot follow here.
// A panel's presses and drags against a real session: what it sends takes the host path a render view's events take,
// and a send from a state the load check never saw is judged then, by the session. And the theme the page gives panels.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../../../core/load.js";
import { COLORS } from "../../../panel/index.js";
import { createPanelView } from "../../../view/panel-live.js";
import { fakeDocument } from "../../../view/fixtures/fake-dom.js";
import { createSession } from "../session.js";
import { headless } from "../view-check.js";
import { withPanel } from "../fixtures/panel-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
};
const dir = (p) => fileURLToPath(new URL(`../../../../examples/render/${p}`, import.meta.url));

/** The board with a panel that sends, over a real session, drawn on a stand-in DOM. */
async function board(layout) {
  const pins = await withPanel(readPackageDir(dir("pins")), { ui: "pins.ui.js", text: "export function layout(snapshot, ui) { return ui.col({}); }\n" });
  const glue = { path: "workbench.js", text: readFileSync(dir("workbench.js"), "utf8").replace('board.view.panel, "controls"', 'board.view.panel, board.view.list, "controls"') };
  const loaded = await loadWorkbench({ packages: { pins, tag: readPackageDir(dir("tag")) }, glue }, env);
  const h = headless();
  const session = createSession(loaded, { requestFrame: h.requestFrame });
  session.page.unlock?.();
  session.start();
  h.frames(2);
  const doc = fakeDocument();
  const host = doc.createElementNS("http://www.w3.org/1999/xhtml", "wb-panel");
  Object.assign(host, { clientWidth: 240, clientHeight: 160 });
  const refusals = [];
  const view = createPanelView({ host, doc, layout, send: (type, detail) => refusals.push(session.viewEvent("board", type, detail, "list")), later: (fn) => fn() });
  const show = () => { h.frames(1); view.snapshot(session.viewSnapshot("board", "list")); };
  show();
  const all = (el) => [el, ...el.childNodes.flatMap(all)];
  return { session, view, refusals, show, line: (t) => all(host).find((e) => e.textContent === t), input: () => all(host).find((e) => e.localName === "input") };
}

test("a press and a drag on a panel play the part, through the session's own checks", async () => {
  const { session, view, refusals, show, line, input } = await board((s, ui) => ui.col({},
    ui.text(`tilt ${s.params.tilt}`),
    ui.button("level", { send: { param: "tilt", value: 0 } }),
    ui.slider({ min: -40, max: 40, step: 1, value: s.params.tilt, send: { param: "tilt" } })));
  const slider = input();
  slider.value = "12";
  view.input(slider, "preview", 1);
  view.input(slider, "commit", 2);
  show();
  assert.deepEqual(refusals, [[], []]);
  assert.equal(session.viewSnapshot("board", "list").params.tilt, 12);
  assert.ok(line("tilt 12"));
  view.click(line("level"), 3);
  show();
  assert.equal(session.viewSnapshot("board", "list").params.tilt, 0);
  session.stop();
});

test("a send from a state no check saw is refused when it is sent, with the host's code, and changes nothing", async () => {
  // sound at load (the value is 0 while tilt is 0), out of the param's range once a person has moved tilt
  const { session, view, refusals, show, line } = await board((s, ui) => ui.col({},
    ui.button("set", { send: { param: "tilt", value: 30 } }),
    ui.button("more", { send: { param: "tilt", value: s.params.tilt * 3 } })));
  view.click(line("set"), 1);
  show();
  view.click(line("more"), 2);
  assert.deepEqual(refusals.map((r) => r.map((d) => d.code)), [[], ["N008"]]);
  assert.equal(session.viewSnapshot("board", "list").params.tilt, 30);
  session.stop();
});

test("the panel element is no scroll container: a focus below its foot cannot move what the solver placed", () => {
  // the element needs a browser; this pins the one declaration the behavior rests on (tried in WebKit)
  const shell = readFileSync(fileURLToPath(new URL("../../../view/panel-shell.js", import.meta.url)), "utf8");
  assert.match(shell, /\$\{PANEL_TAG\} \{[^\n]*overflow: clip;/);
});

test("the page gives every panel color a value, in light and in dark", () => {
  const css = readFileSync(fileURLToPath(new URL("../host.css", import.meta.url)), "utf8");
  const dark = css.match(/@media \(prefers-color-scheme: dark\) \{[^\n]*\}/g).join("\n");
  const light = css.replace(/@media \(prefers-color-scheme: dark\) \{[^\n]*\}/g, "");
  for (const name of COLORS) {
    const value = light.match(new RegExp(`--panel-${name}:\\s*([^;}]+)`))?.[1];
    assert.ok(value, `--panel-${name} in light`);
    // a color of the page's own palette follows it into the dark; a literal needs a dark value of its own
    if (!value.startsWith("var(")) assert.ok(dark.includes(`--panel-${name}:`), `--panel-${name} in dark`);
  }
});
