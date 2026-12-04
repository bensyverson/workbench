// The editor's picker of source files, as DOM: the Program, and every file each package lists (kit/core's
// package-files.js), grouped by package. A package file is shown in the Program's place, as the panel gives it; the
// Program's own elements are only hidden, so a draft in them stays. It decides nothing: what is listed is the Core's,
// and how a file is shown the panel's.

import { h, fill } from "./dom.js";

/** @import { PackageFile, PackageFiles, FileRead } from "../../core/types.js" */
/** How a file is shown: `tag` whether it can be edited, `said` what else its head says, its element and what acts on it. @typedef {{ tag: string, said: string | null, body: any, actions: any[] }} FileView */
/** What shows a file; `drafted` marks its option. @typedef {(pkg: PackageFiles, path: string, drafted: (is: boolean) => void) => FileView} FileViewer */

/** The picker's value for the Program. */
const PROGRAM = "program";
const DRAFT = "the Program has an unapplied draft";
/** What an option adds while its file holds a draft. */
const DRAFTED = " [unapplied draft]";

/** @param {PackageFile["role"]} role @returns {string} what an option says of a file, after its path */
const said = (role) => (role === "other" ? "" : ` (${role === "ui" ? "UI" : role})`);

/** What stands for a file with no text to show. @param {FileRead} r */
export function unshown(r) {
  switch (r.state) {
    case "binary": return h("p", { class: "dim" }, `Binary file (${r.bytes} bytes): not shown.`);
    case "large": return h("p", { class: "dim" }, `${r.bytes} bytes: too large to show.`);
    default: return h("p", { class: "dim" }, "The package lists this file and the page does not have it: see the diagnostics.");
  }
}

/**
 * @param {{
 *   packages: PackageFiles[],
 *   view: FileViewer,
 *   program: { label: string, body: any, actions: any[] } | null,
 *   chosen: (file: { path: string, title: string } | null) => void,
 * }} o  `view` how a file is shown, asked as it is picked and on each `refresh`; `drafted` marks its option; `program`
 *   the Program's option, its element, and what acts on it (Apply and the rest), hidden with it; null for packages
 *   alone, which show their first file; `chosen` is told what is put in front, null the Program, `title` naming the
 *   file's package as the picker does
 */
export function createFilePicker(o) {
  const { program } = o;
  /** A package as the picker names it: with the label it was given under when another has its name. @param {PackageFiles} pkg */
  const titled = (pkg) => `package ${pkg.name}${o.packages.some((p) => p !== pkg && p.name === pkg.name) ? ` (${pkg.label})` : ""}`;
  /** @type {Map<string, { pkg: PackageFiles, path: string, option: any, label: string }>} */
  const files = new Map();
  const groups = o.packages.map((pkg) => h("optgroup", { label: titled(pkg) }, pkg.files.map((f) => {
    const value = `file${files.size}`;
    const label = `${f.path}${said(f.role)}`;
    const option = h("option", { value }, label);
    files.set(value, { pkg, path: f.path, option, label });
    return option;
  })));
  const programOption = program ? h("option", { value: PROGRAM }, program.label) : null;
  const select = h("select", { class: "file-pick", "aria-label": "source file", onchange: () => choose(select.value) },
    program ? h("optgroup", { label: "Program" }, programOption) : null, groups);
  const actions = h("span", { class: "editor-actions" }, program?.actions ?? []);
  const fileActions = h("span", { class: "editor-actions" });
  const draft = h("span", { class: "dim" });
  const file = h("div", { class: "pkgfile" });
  let programDrafted = false;
  /** The element of the file shown, so a refresh that changes nothing leaves it (and a cursor in it) where it is. @type {unknown} */
  let body = null;

  /** Marks a file's option while it holds a draft. @param {{ option: any, label: string }} file */
  const marking = ({ option, label }) => (/** @type {boolean} */ is) => { const text = is ? `${label}${DRAFTED}` : label; if (option.textContent !== text) option.textContent = text; };

  /** @param {string} value */
  function put(value) {
    const picked = files.get(value);
    if (!picked) return;
    const { pkg, path } = picked;
    const view = o.view(pkg, path, marking(picked));
    if (view.body === body) return;
    body = view.body;
    fill(file, h("div", { class: "file-head" }, h("span", { class: "tag" }, view.tag), h("span", null, `${path}, ${titled(pkg)}`), view.said ? h("span", { class: "dim" }, view.said) : null, draft), view.body);
    fill(fileActions, view.actions);
  }

  /** @param {string} value */
  function choose(value) {
    select.value = value;
    const picked = files.has(value);
    if (program) program.body.hidden = picked;
    actions.hidden = picked;
    fileActions.hidden = !picked;
    file.hidden = !picked;
    body = null;
    const front = files.get(value);
    o.chosen(front ? { path: front.path, title: titled(front.pkg) } : null);
    if (!picked) { fill(file); fill(fileActions); return; }
    draft.textContent = programDrafted ? DRAFT : "";
    put(value);
  }
  choose(program ? PROGRAM : files.keys().next().value ?? PROGRAM);

  return {
    bar: h("div", { class: "editor-bar" }, select, actions, fileActions),
    file,
    showProgram() { if (program && select.value !== PROGRAM) choose(PROGRAM); },
    /** What marks a listed file's option, for a draft of a file not picked yet. @param {string} label @param {string} path */
    drafted(label, path) { const found = [...files.values()].find((f) => f.pkg.label === label && f.path === path); return found ? marking(found) : () => {}; },
    /** The file in front may be another version's. */
    refresh() { put(select.value); },
    /** Whether the Program holds an unapplied draft, which its option and a file in front say. @param {boolean} is */
    programDrafted(is) {
      programDrafted = is;
      draft.textContent = is ? DRAFT : "";
      const text = `${program?.label ?? ""}${is ? DRAFTED : ""}`;
      if (programOption && programOption.textContent !== text) programOption.textContent = text;
    },
  };
}
