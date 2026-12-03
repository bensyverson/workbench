// The editor stage's DOM (the generated view `editor`): the Program's text and each package's text files, each in a
// textarea over a <pre> with Apply, Undo and Redo. A view of a Core: the texts, their history, each write and what a
// draft does while its file moves (editor.js's createDraft) are the Core's folder's; this wires them to elements. A
// draft is kept per file for as long as the workbench is open, and only its own Apply replaces it. The panel answers
// only the workbench it was built for, so an earlier one's write or show never reaches a later one's view. A line to
// be shown (`reveal`, the Core's selection) is marked in the Program's <pre> behind its textarea, which is not
// focused: it would take the run's keys. A picker puts a package file in the Program's place, whose elements stay
// behind it as they are.

import { h, fill, setText } from "./dom.js";
import { createDraft } from "../../core/editor.js";
import { lineFeeds } from "../../core/package-files.js";
import { codeView } from "./views.js";
import { createFilePicker, unshown } from "./file-picker.js";

/** @import { PackageFiles, FileRead } from "../../core/types.js" */
/** @import { ActionFile, ActionLine } from "./action-run.js" */

/**
 * What the panel needs of a Core (kit/core/core.js).
 * @typedef {object} EditorCore
 * @property {number} opened
 * @property {{ source: string, sourceName: string, program?: import("../../core/load.js").Loaded["program"] } | null} loaded
 * @property {string | null} text
 * @property {boolean} canUndo
 * @property {boolean} canRedo
 * @property {(draft: string) => Promise<unknown>} apply
 * @property {() => Promise<unknown>} undo
 * @property {() => Promise<unknown>} redo
 * @property {() => PackageFiles[]} packageFiles
 * @property {(label: string, path: string) => FileRead} readPackageFile
 * @property {(label: string, path: string, draft: string) => Promise<unknown>} applyFile
 * @property {(label: string) => ActionFile | null} packageBundle
 */

/** What a textarea says of its draft: `edited` one whose file stands as it was typed on, `under` one it has moved under. */
const PROGRAM_NOTES = Object.freeze({
  edited: "edited: Apply builds it",
  under: "edited, and the text changed under this draft (a write-back, an undo or redo, or a move along the timeline): Apply builds the draft as it is, over that change",
});
const FILE_NOTES = Object.freeze({
  edited: "edited: Apply loads a new version of the package and starts a new run",
  under: "edited, and the file changed under this draft (an undo, a redo or a move to another version): Apply builds the draft as it is, over that change",
});

/** @param {{ box: () => any, core: EditorCore, save?: (file: ActionFile) => Promise<ActionLine> }} o  `box()` the panel's element; `save` hands a file to the viewer */
export function createEditorPanel(o) {
  const { core } = o;
  /** The Program's editor and the package files' (by label and path), and the workbench they were built for. @type {{ opened: number, program: Pane, files: Map<string, Pane> } | null} */
  let view = null;
  /** The read-only view and the workbench it was built for, when there is no text to edit. @type {{ opened: number, code: any } | null} */
  let read = null;
  /** The picker of package files, when what is loaded has packages. @type {ReturnType<typeof createFilePicker> | null} */
  let picker = null;

  /**
   * The <pre> under a textarea holds the same text, and gives it its size; the marked line, if any, is a box of its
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

  /** @typedef {ReturnType<typeof pane>} Pane */
  /**
   * One file's editor: its textarea, Apply, Undo and Redo, and what its draft is.
   * @param {{
   *   opened: number, name: string, title: string, notes: typeof PROGRAM_NOTES | typeof FILE_NOTES,
   *   source: () => string | null, apply: (draft: string) => Promise<unknown>, drafted: (is: boolean) => void,
   * }} p  `source` the file's text in force, as a textarea gives it
   */
  function pane(p) {
    const draft = createDraft(p.source() ?? "");
    const current = () => view?.opened === p.opened && core.opened === p.opened;
    const area = h("textarea", { class: "editor-text", spellcheck: "false", "aria-label": p.name, oninput: () => { draft.type(area.value); paint(mirror, area.value); mark(); } });
    const mirror = h("pre", { class: "editor-pre", "aria-hidden": "true" });
    const note = h("span", { class: "dim" });
    const write = () => { if (area.value !== draft.value) area.value = draft.value; paint(mirror, draft.value); };
    // Undo and Redo move every file's text under its draft; the Core's notice does too, and a host may give none
    /** @param {Promise<unknown>} asked */
    const moved = (asked) => asked.then(() => { if (current()) show(); });
    const apply = () => {
      if (area.value !== draft.value) draft.type(area.value);
      const submitted = draft.value;
      draft.submit(submitted);
      // a write that kept nothing (refused, or stale) leaves the draft as it is: it is the person's only copy
      p.apply(submitted).then((r) => {
        if (!current()) return;
        const text = p.source();
        if (/** @type {{ ok?: boolean } | undefined} */ (r)?.ok === true && text !== null) { draft.applied(submitted, text); write(); }
        else draft.refused(submitted);
        show();
      });
    };
    const buttons = {
      apply: h("button", { class: "btn sm", title: p.title, onclick: apply }, "Apply"),
      undo: h("button", { class: "btn sm", onclick: () => moved(core.undo()) }, "Undo"),
      redo: h("button", { class: "btn sm", onclick: () => moved(core.redo()) }, "Redo"),
    };
    const mark = () => {
      const edited = area.value !== p.source();
      setText(note, !edited ? "" : draft.under ? p.notes.under : p.notes.edited);
      p.drafted(edited);
      buttons.undo.disabled = !core.canUndo; buttons.redo.disabled = !core.canRedo;
    };
    area.value = draft.value;
    paint(mirror, draft.value);
    return {
      area, mirror, mark,
      body: h("div", { class: "editor" }, mirror, area),
      actions: [buttons.apply, buttons.undo, buttons.redo, note],
      /** The file's text may have moved. @param {boolean} [force]  the file's text takes the draft's place */
      follow(force = false) {
        const text = p.source();
        if (text === null) return;
        const was = draft.value;
        if (force) draft.take(text); else draft.follow(text);
        if (force || draft.value !== was) write();
        mark();
      },
    };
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
    if (view?.opened === core.opened) found = paint(view.program.mirror, view.program.area.value, line);
    else if (read?.opened === core.opened) {
      Array.from(read.code.children).forEach((/** @type {any} */ row, i) => row.classList.toggle("revealed", i + 1 === line));
      found = line === null ? null : read.code.children[line - 1] ?? null;
    }
    found?.scrollIntoView({ block: "center", inline: "nearest" });
  }

  /**
   * The textareas after the Core's texts moved: each unedited one follows its file; an edited one keeps its draft,
   * rebased or said to be under a changed text. A view built for an earlier workbench changes nothing.
   * @param {boolean} [force]  the Program's text takes its draft's place
   */
  function show(force = false) {
    if (!view || view.opened !== core.opened) return;
    view.program.follow(force);
    for (const file of view.files.values()) file.follow();
    picker?.refresh();
  }

  /**
   * What the picker shows of a package file: its editor, or for one that cannot be edited its lines (or why there are
   * none), and the package's download.
   * @param {number} opened
   */
  function fileViews(opened) {
    /** The read-only bodies, each kept while what it shows stands. @type {Map<string, { of: string, body: any }>} */
    const shown = new Map();
    /** Each package's download button, one per file's view. @type {Map<string, any[]>} */
    const downloads = new Map();
    /** @param {PackageFiles} pkg @param {string} key */
    function download(pkg, key) {
      const had = downloads.get(key);
      if (had || !o.save) return had ?? [];
      const said = h("span", { class: "dim", role: "status" });
      const press = () => {
        const file = core.opened === opened ? core.packageBundle(pkg.label) : null;
        if (!file) return;
        const drafts = [...view?.files ?? []].some(([k, p]) => k.startsWith(`${pkg.label}\0`) && p.area.value !== lineFeeds(core.readPackageFile(pkg.label, k.slice(pkg.label.length + 1)).text ?? ""));
        o.save?.(file).then((line) => { said.textContent = `${line.text}${drafts ? "; unapplied drafts are not in it" : ""}`; });
      };
      const made = [h("button", { class: "btn sm", title: "the package's files as they are in force, as one bundle file the page's Bundle upload reads", onclick: press }, "Download package"), said];
      downloads.set(key, made);
      return made;
    }
    /**
     * @param {PackageFiles} pkg @param {string} path @param {(is: boolean) => void} drafted
     * @returns {import("./file-picker.js").FileView}
     */
    return (pkg, path, drafted) => {
      const key = `${pkg.label}\0${path}`;
      const r = core.readPackageFile(pkg.label, path);
      const program = core.loaded?.program;
      const copy = program?.kind === "preset" && program.example === path && program.package === pkg.name ? "the package's own copy of the example: an edit of it does not change the Program" : null;
      const mine = view?.files.get(key);
      if (view && r.state === "text" && !r.locked) {
        let file = mine;
        if (!file) {
          file = pane({
            opened, name: `${path} of package ${pkg.label}`, title: "load a new version of the package and run it (one undo step)", notes: FILE_NOTES, drafted,
            source: () => { const now = core.readPackageFile(pkg.label, path); return now.state === "text" ? lineFeeds(now.text) : null; },
            apply: (draft) => core.applyFile(pkg.label, path, draft),
          });
          view.files.set(key, file);
        }
        file.mark();
        return { tag: "editable", said: copy, body: file.body, actions: [...file.actions, ...download(pkg, key)] };
      }
      const of = `${r.state}\0${r.bytes}\0${r.text ?? ""}`;
      let was = shown.get(key);
      if (was?.of !== of) { was = { of, body: r.state === "text" ? codeView(r.text, path) : unshown(r) }; shown.set(key, was); }
      return { tag: "read only", said: r.locked ?? null, body: was.body, actions: download(pkg, key) };
    };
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
      picker = createFilePicker({ packages, view: fileViews(opened), program: program && { ...program, label } });
      fill(o.box(), picker.bar, program?.body, picker.file);
    };
    if (text === null) {
      if (!packages.length || loaded?.source) read = { opened, code: codeView(loaded?.source ?? "", name) };
      place(read && { body: read.code, actions: [] });
      return;
    }
    const program = pane({
      opened, name: "the Program's text", title: "build the text and run it (one undo step)", notes: PROGRAM_NOTES,
      source: () => (core.text === null ? null : lineFeeds(core.text)),
      apply: (draft) => core.apply(draft),
      drafted: (is) => picker?.programDrafted(is),
    });
    view = { opened, program, files: new Map() };
    place(program);
    show(true);
  }

  return { build, show, reveal };
}
