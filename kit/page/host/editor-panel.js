// The editor stage's DOM (the generated view `editor`): the Program's text in a textarea over a <pre>, with Apply,
// Undo and Redo. A view of a Core: the text, its history and each write are the Core's. A draft held while the text
// moves (a write lands, or the timeline moves to another moment's) is rebased onto the new text when the two changes do
// not meet, else kept and said to be under a changed text, and is never overwritten; back on a text it was shown on, it
// reads as it did there. The panel answers only the workbench it was built for, so an earlier one's write or show never reaches a later one's view.
// A line to be shown (`reveal`, the Core's selection) is marked in the <pre> behind the textarea, which is not focused:
// it would take the run's keys. A picker puts any package file the Core lists in the Program's place, read only; the
// textarea and its draft stay as they are behind it.

import { h, fill } from "./dom.js";
import { rebaseDraft } from "../../core/editor.js";
import { codeView } from "./views.js";
import { createFilePicker } from "./file-picker.js";

/**
 * What the panel needs of a Core (kit/core/core.js).
 * @typedef {object} EditorCore
 * @property {number} opened
 * @property {{ source: string, sourceName: string } | null} loaded
 * @property {string | null} text
 * @property {boolean} canUndo
 * @property {boolean} canRedo
 * @property {(draft: string) => Promise<unknown>} apply
 * @property {() => Promise<unknown>} undo
 * @property {() => Promise<unknown>} redo
 * @property {() => import("../../core/types.js").PackageFiles[]} packageFiles
 * @property {(label: string, path: string) => import("../../core/types.js").FileRead} readPackageFile
 */

/** @param {{ box: () => any, core: EditorCore }} o  `box()` the panel's element */
export function createEditorPanel(o) {
  const { core } = o;
  /**
   * The view and the workbench it was built for. `shown` is the text the person's draft was made from, `under` is set
   * while a text the draft could not take sits under it, and `drafts` keeps how the draft read on each text it left,
   * until the person types again.
   * @type {{ opened: number, area: any, mirror: any, mark: () => void, shown: string, under: boolean, drafts: Map<string, string> } | null}
   */
  let view = null;
  /** The read-only view and the workbench it was built for, when there is no text to edit. @type {{ opened: number, code: any } | null} */
  let read = null;
  /** The picker of package files, when what is loaded has packages. @type {ReturnType<typeof createFilePicker> | null} */
  let picker = null;

  /**
   * The <pre> under the textarea holds the same text, and gives it its size; the marked line, if any, is a box of its
   * own, whose line break stands for the one after the line.
   * @param {any} mirror @param {string} text @param {number | null} [line]  counted from 1
   * @returns {any} the mark, or null
   */
  function paint(mirror, text, line = null) {
    const lines = text.split("\n");
    if (line === null || line > lines.length) { mirror.textContent = text + "\n"; return null; }
    const mark = h("mark", null, lines[line - 1] || " ");
    fill(mirror, lines.slice(0, line - 1).map((l) => `${l}\n`).join(""), mark, lines.slice(line).map((l) => `${l}\n`).join(""));
    return mark;
  }

  /**
   * Shows a line: marked and scrolled into view; null takes the mark away. In the textarea's view the line is the
   * draft's, and typing takes the mark away.
   * @param {{ line: number } | null} selection  the Core's
   */
  function reveal(selection) {
    const line = selection?.line ?? null;
    /** @type {any} */
    let found = null;
    // the line is the Program's, so the Program comes to the front to show it
    if (line !== null && (view ?? read)?.opened === core.opened) picker?.showProgram();
    if (view?.opened === core.opened) found = paint(view.mirror, view.area.value, line);
    else if (read?.opened === core.opened) {
      Array.from(read.code.children).forEach((/** @type {any} */ row, i) => row.classList.toggle("revealed", i + 1 === line));
      found = line === null ? null : read.code.children[line - 1] ?? null;
    }
    found?.scrollIntoView({ block: "center", inline: "nearest" });
  }

  /**
   * The textarea after the Core's text moved: an unedited one follows it; an edited one gets the new text rebased under
   * the person's draft (rebaseDraft), or, when the two changes meet, keeps the draft and says the text changed under
   * it. A view built for an earlier workbench changes nothing.
   * @param {boolean} [force]  the person's own Apply, Undo or Redo: the textarea shows the text
   */
  function show(force = false) {
    const e = view, text = core.text;
    if (!e || e.opened !== core.opened || text === null) return;
    /** @param {string} t */
    const put = (t) => { e.area.value = t; paint(e.mirror, t); };
    if (force || (e.area.value === e.shown && !e.drafts.size)) { put(text); e.shown = text; e.under = false; e.drafts.clear(); }
    else if (text === e.shown) e.under = false;
    else {
      e.drafts.set(e.shown, e.area.value);
      // as it read there before: a rebase there and back again need not give the same text
      const was = e.drafts.get(text);
      const r = was === undefined ? rebaseDraft(e.shown, e.area.value, text) : /** @type {const} */ ({ ok: true, text: was });
      if (r.ok) { put(r.text); e.shown = text; e.under = false; } else e.under = true;
    }
    e.mark();
  }

  /**
   * The editor for the workbench now open: its text, Apply, Undo and Redo, and the picker of package files. One with no
   * text to edit shows it read-only, and packages alone show their files.
   */
  function build() {
    const { loaded, opened, text } = core;
    view = null;
    read = null;
    picker = null;
    const packages = core.packageFiles();
    const name = loaded?.sourceName ?? "";
    /** @param {{ body: any, actions: any[] } | null} program  the Program's element and what acts on it */
    const place = (program) => {
      if (!packages.length) { fill(o.box(), program?.actions.length ? h("div", { class: "editor-bar" }, program.actions) : null, program?.body); return; }
      const label = `${name} (the Program, ${text === null ? "did not build" : "editable"})`;
      picker = createFilePicker({ packages, read: (pkg, path) => core.readPackageFile(pkg, path), program: program && { ...program, label } });
      fill(o.box(), picker.bar, program?.body, picker.file);
    };
    if (text === null) {
      if (!packages.length || loaded?.source) read = { opened, code: codeView(loaded?.source ?? "", name) };
      place(read && { body: read.code, actions: [] });
      return;
    }
    const area = h("textarea", { class: "editor-text", spellcheck: "false", "aria-label": "the Program's text", oninput: () => { view?.drafts.clear(); paint(mirror, area.value); mark(); } });
    const mirror = h("pre", { class: "editor-pre", "aria-hidden": "true" });
    const note = h("span", { class: "dim" });
    // a write that kept nothing (refused, or stale) leaves the draft as it is: it is the person's only copy
    /** @param {Promise<unknown>} p */
    const after = (p) => p.then((r) => { if (view?.opened === opened) show(/** @type {{ ok?: boolean } | undefined} */ (r)?.ok === true); });
    const buttons = {
      apply: h("button", { class: "btn sm", title: "build the text and run it (one undo step)", onclick: () => after(core.apply(area.value)) }, "Apply"),
      undo: h("button", { class: "btn sm", onclick: () => after(core.undo()) }, "Undo"),
      redo: h("button", { class: "btn sm", onclick: () => after(core.redo()) }, "Redo"),
    };
    const mark = () => {
      const edited = area.value !== core.text;
      note.textContent = !edited ? "" : view?.under ? "edited, and the text changed under this draft (a write-back, or a move along the timeline): Apply builds the draft as it is, over that change" : "edited: Apply builds it";
      picker?.drafted(edited);
      buttons.undo.disabled = !core.canUndo; buttons.redo.disabled = !core.canRedo;
    };
    view = { opened, area, mirror, mark, shown: text, under: false, drafts: new Map() };
    place({ body: h("div", { class: "editor" }, mirror, area), actions: [buttons.apply, buttons.undo, buttons.redo, note] });
    show(true);
  }

  return { build, show, reveal };
}
