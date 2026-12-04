// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// A stand-in DOM and a person at the editor panel over a real Core, for the editor's tests.
import assert from "node:assert/strict";
import { createCore } from "../../../core/core.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { env } from "./examples-fixture.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.own = ""; this.classList = { names: new Set(), toggle: (n, on) => { if (on) this.classList.names.add(n); else this.classList.names.delete(n); } }; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { this.children.push(...c); }
  replaceChildren(...c) { this.children = [...c]; this.own = ""; }
  get textContent() { return this.own + this.children.map((c) => c.textContent).join(""); }
  set textContent(t) { this.children = []; this.own = t; }
  scrollIntoView() {}
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { own: text }) };
const { createEditorPanel } = await import("../editor-panel.js");

export const all = (n) => [n, ...n.children.flatMap(all)];
/** What is on the page: nothing under a hidden element. */
const shown = (n) => (n.hidden ? [] : [n, ...n.children.flatMap(shown)]);

export async function desk(open) {
  const core = createCore({ env, requestFrame: frames().requestFrame, createSession });
  const box = new FakeNode("div");
  const saved = [];
  /** The view's heading, each time it is named. */
  const headings = [];
  const panel = createEditorPanel({ box: () => box, core, heading: (name) => headings.push(name), save: async (file) => { saved.push(file); return { kind: "ok", text: `downloaded ${file.name}` }; } });
  core.subscribe((c) => { if (c === "text") panel.show(); else if (c === "selection") panel.reveal(core.selection); });
  await open(core);
  panel.build();
  const find = (tag) => shown(box).find((n) => n.tag === tag);
  const select = () => find("select");
  const options = () => all(select()).filter((n) => n.tag === "option");
  const groups = () => all(select()).filter((n) => n.tag === "optgroup");
  /** Picks the option of a package's file (or the Program, with no package) as a person does. */
  const pick = (pkg, path) => {
    const group = groups().find((g) => g.attrs.label === (pkg ? `package ${pkg}` : "Program"));
    const option = all(group).find((n) => n.tag === "option" && n.textContent.startsWith(path));
    assert.ok(option, `an option for ${pkg}/${path}`);
    select().value = option.value;
    select().onchange();
  };
  const area = () => find("textarea");
  const button = (label) => shown(box).find((n) => n.tag === "button" && n.textContent === label);
  const shownButtons = () => shown(box).filter((n) => n.tag === "button");
  /** The lines of the read-only file shown. */
  const lines = () => shown(box).filter((n) => n.attrs.class === "ln").map((n) => n.children[1].textContent);
  const text = () => shown(box).map((n) => n.own).join("\n");
  /** Types a draft into the textarea shown. */
  const type = (value) => { area().value = value; area().oninput(); };
  /** Presses a button of what is shown, and waits for what it asks. */
  const press = async (label) => { button(label).onclick(); await settle(); };
  return { core, panel, box, saved, headings, select, options, groups, pick, area, button, shownButtons, lines, text, type, press };
}
/** The paths the picker marks as holding an unapplied draft. */
export const marked = (d) => d.options().filter((o) => /unapplied draft/.test(o.textContent)).map((o) => o.textContent.split(" ")[0]).sort();
export const settle = async () => { for (let i = 0; i < 200; i++) await new Promise((r) => setTimeout(r, 1)); };
