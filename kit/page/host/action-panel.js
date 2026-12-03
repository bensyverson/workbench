// The Actions section of the Run view: a button for each action the loaded workbench's packages declare, with its
// progress and Cancel while it runs and what it said when it ended. Thin: which actions, what they are handed, how they
// run and how a file is delivered are action-run.js's (tested); this only draws and holds each button's state.

import { h, refill } from "./dom.js";
import { actionsOf, labelOf, runDeclared, deliver } from "./action-run.js";

/** @import { ActionLine, ActionFile } from "./action-run.js" */

/** A Blob link: the delivery of a local page, where nothing has the artifact's `downloads`. @param {ActionFile} file */
export function blobLink(file) {
  const url = URL.createObjectURL(new Blob([/** @type {BlobPart} */ (file.bytes)], { type: file.type }));
  const a = h("a", { href: url, download: file.name });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

/** An artifact's `downloads` as `now`, once it resolves; null where there is none. @param {any} claude  the artifact's `window.claude` */
function downloadsOf(claude) {
  const held = { now: /** @type {any} */ (null) };
  Promise.resolve(claude?.use?.("downloads")).then((d) => { held.now = d ?? null; }, () => {});
  return held;
}

/**
 * What hands a file to the viewer, outside an action (action-run.js's `deliver`).
 * @param {any} claude @param {(file: ActionFile) => void} [link]
 * @returns {(file: ActionFile) => Promise<ActionLine>}
 */
export function fileSaver(claude, link = blobLink) {
  const downloads = downloadsOf(claude);
  return (file) => deliver(file, { downloads: downloads.now, link });
}

/**
 * @param {{
 *   box: any, list: any, core: any, importModule: (url: string) => Promise<any>, claude?: any,
 *   link?: (file: ActionFile) => void, partBox?: (part: string) => any,
 * }} o  `box` the section (hidden when there are no actions), `list` its body; `claude` the artifact's `window.claude`;
 *   `partBox(part)` the part's own panel's box for the same buttons (null where there is none), hidden when the part has no action
 */
export function createActionPanel({ box, list, core, importModule, claude, link = blobLink, partBox = () => null }) {
  const downloads = downloadsOf(claude);
  /** @type {Map<string, { abort: AbortController | null, progress: number | null, line: ActionLine | null }>} */
  let states = new Map();
  let opened = -1;
  const state = (/** @type {string} */ id) => { let s = states.get(id); if (!s) { s = { abort: null, progress: null, line: null }; states.set(id, s); } return s; };

  /** @param {import("./action-run.js").ActionEntry} a */
  async function press(a) {
    const s = state(a.id);
    if (s.abort) return;
    const abort = new AbortController();
    Object.assign(s, { abort, progress: null, line: null });
    draw();
    const line = await runDeclared(a, { core, importModule, downloads: downloads.now, link, signal: abort.signal, onProgress: (f) => { s.progress = f; draw(); } });
    // another workbench opened meanwhile: its panel is not this one's
    if (states.get(a.id) !== s) return;
    Object.assign(s, { abort: null, progress: null, line });
    draw();
  }

  function draw() {
    const all = actionsOf(core.loaded);
    box.hidden = all.length === 0;
    const run = core.run;
    /** One action's row: its button, progress and Cancel while it runs, and what it said. @param {import("./action-run.js").ActionEntry} a */
    const row = (a) => {
      const s = state(a.id);
      return h("div", { class: "action" },
        h("button", { class: "btn sm", disabled: !!s.abort || !run, title: `${a.gives === "edits" ? "edits the text" : "gives a file"}: ${a.module} ${a.export}`, onclick: () => press(a) }, labelOf(a, all)),
        s.abort ? h("progress", { max: "1", value: s.progress ?? undefined, "aria-label": "progress" }) : null,
        s.abort ? h("button", { class: "btn sm", onclick: () => s.abort?.abort() }, "Cancel") : null,
        s.line ? h("span", { class: s.line.kind === "error" ? "bad" : "dim", role: s.line.kind === "error" ? "alert" : "status" }, s.line.text) : null);
    };
    refill(list, all.map(row));
    // the same rows in each part's own panel: a person at a part's params finds its actions there (the Parts view)
    for (const { name: part } of /** @type {Array<{ name: string }>} */ (core.loaded?.composed?.parts ?? [])) {
      const mine = partBox(part), own = all.filter((a) => a.part === part);
      if (!mine) continue;
      refill(mine, own.map(row));
      mine.hidden = own.length === 0;
    }
  }

  return {
    /** Draws again for the load and the run in front; a workbench opened since the last draw starts every button over. */
    update() {
      if (core.opened !== opened) { opened = core.opened; for (const s of states.values()) s.abort?.abort(); states = new Map(); }
      draw();
    },
  };
}
