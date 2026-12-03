// The editor's picker of source files, as DOM: the Program, and every file each package lists (kit/core's
// package-files.js), grouped by package. A package file is shown in the Program's place, read only, line by line; the
// Program's own elements are only hidden, so a draft in them stays. It decides nothing: what is listed, and what of a
// file can be shown, is the Core's.

import { h, fill } from "./dom.js";
import { codeView } from "./views.js";

/** @import { PackageFile, PackageFiles, FileRead } from "../../core/types.js" */

/** The picker's value for the Program. */
const PROGRAM = "program";
const DRAFT = "the Program has an unapplied draft";

/** @param {PackageFile["role"]} role @returns {string} what an option says of a file, after its path */
const said = (role) => (role === "other" ? "" : ` (${role === "ui" ? "UI" : role})`);

/** @param {string} path @param {FileRead} r */
function body(path, r) {
  switch (r.state) {
    case "text": return codeView(r.text, path);
    case "binary": return h("p", { class: "dim" }, `Binary file (${r.bytes} bytes): not shown.`);
    case "large": return h("p", { class: "dim" }, `${r.bytes} bytes: too large to show.`);
    case "missing": return h("p", { class: "dim" }, "The package lists this file and the page does not have it: see the diagnostics.");
  }
}

/**
 * @param {{
 *   packages: PackageFiles[],
 *   read: (label: string, path: string) => FileRead,
 *   program: { label: string, body: any, actions: any[] } | null,
 * }} o  `program` the Program's option, its element, and what acts on it (Apply and the rest), hidden with it; null for
 *   packages alone, which show their first file
 */
export function createFilePicker(o) {
  const { program } = o;
  /** A package as the picker names it: with the label it was given under when another has its name. @param {PackageFiles} pkg */
  const titled = (pkg) => `package ${pkg.name}${o.packages.some((p) => p !== pkg && p.name === pkg.name) ? ` (${pkg.label})` : ""}`;
  /** @type {Map<string, { pkg: PackageFiles, path: string }>} */
  const files = new Map();
  const groups = o.packages.map((pkg) => h("optgroup", { label: titled(pkg) }, pkg.files.map((f) => {
    const value = `file${files.size}`;
    files.set(value, { pkg, path: f.path });
    return h("option", { value }, `${f.path}${said(f.role)}`);
  })));
  const select = h("select", { class: "file-pick", "aria-label": "source file", onchange: () => choose(select.value) },
    program ? h("optgroup", { label: "Program" }, h("option", { value: PROGRAM }, program.label)) : null, groups);
  const actions = h("span", { class: "editor-actions" }, program?.actions ?? []);
  const draft = h("span", { class: "dim" });
  const file = h("div", { class: "pkgfile" });
  let drafted = false;

  /** @param {string} value */
  function choose(value) {
    select.value = value;
    const picked = files.get(value);
    if (program) program.body.hidden = !!picked;
    actions.hidden = !!picked;
    file.hidden = !picked;
    if (!picked) { fill(file); return; }
    const { pkg, path } = picked;
    draft.textContent = drafted ? DRAFT : "";
    fill(file, h("div", { class: "file-head" }, h("span", { class: "tag" }, "read only"), h("span", null, `${path}, ${titled(pkg)}`), draft), body(path, o.read(pkg.label, path)));
  }
  choose(program ? PROGRAM : files.keys().next().value ?? PROGRAM);

  return {
    bar: h("div", { class: "editor-bar" }, select, actions),
    file,
    showProgram() { if (program && select.value !== PROGRAM) choose(PROGRAM); },
    /** Whether the Program holds an unapplied draft, which a file in front says. @param {boolean} is */
    drafted(is) { drafted = is; draft.textContent = is ? DRAFT : ""; },
  };
}
