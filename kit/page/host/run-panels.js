// What a run puts on the page outside its views, and what is taken back when nothing runs: the column a layout of views
// takes, and each part's param editors. Tested over a stand-in DOM; main.js only calls it. `$` is the page's element by
// id (index.html).

import { h, fill } from "./dom.js";
import { paramEditor } from "./views.js";
import { placedGenerated } from "./view-layout.js";

/** @typedef {(id: string) => any} ById */

/** The heading each placed generated view leaves in the panes, which says nothing while a layout holds the element. */
const HEADINGS = /** @type {Record<string, string>} */ ({ diagnostics: "diag-head", editor: "code-head" });

/**
 * Gives the page's main area to a layout of views, or back to the panes: the layout's column and the panes beside it
 * (host.css, #app.has-views), the lock's one gesture asked for over the views (the bezel it sat in is put away while it
 * holds nothing), and the headings of the generated views the layout places.
 * @param {ById} $ @param {any} layout  the composed record's `layout`, or null
 */
export function placeLayout($, layout) {
  $("viewcol").hidden = !layout;
  $("app").classList.toggle("has-views", !!layout);
  if (layout) $("views").after($("lock")); else $("textstage").before($("lock"));
  const placed = placedGenerated(layout);
  for (const [name, head] of Object.entries(HEADINGS)) $(head).hidden = placed.includes(name);
}

/**
 * Nothing runs: no part, control, key, text, why entry or scrub range of an earlier load is left, `why` is the status,
 * and the diagnostics are listed. The views stage is destroyed before this, so the elements it borrowed are back.
 * @param {ById} $ @param {string} why @param {() => void} diagnostics  lists the load's diagnostics
 */
export function showNothing($, why, diagnostics) {
  placeLayout($, null);
  for (const id of ["parts", "controls", "textstage"]) fill($(id));
  $("textstage").hidden = true;
  $("lock").hidden = true;
  $("keys").textContent = "";
  $("why").textContent = "";
  $("pause").textContent = "Pause";
  const scrub = $("scrub");
  scrub.max = "0";
  scrub.value = "0";
  $("status").textContent = why;
  diagnostics();
}

/**
 * A part's param editors: one per param the record in force declares (an edited text may add, rename or remove one),
 * showing the run's values (`run.params`, which a rewind changes). The section around the box is hidden when there are
 * none.
 * @param {any} box  in its section
 * @param {{ recordOf: (part: string) => Record<string, any>, paramAnnotation: (part: string, name: string, state: any, params: Record<string, any>) => any }} session
 * @param {{ part: string, state: any, params: Record<string, any> }} p  the part's snapshot
 * @param {(name: string, value: any) => void} edit
 */
export function fillParams(box, session, p, edit) {
  const declared = Object.entries(/** @type {Record<string, any>} */ (session.recordOf(p.part).params ?? {}));
  fill(box, declared.map(([name, decl]) => paramEditor(name, decl, session.paramAnnotation(p.part, name, p.state, p.params), (v) => edit(name, v), p.params[name])));
  box.parentElement.hidden = declared.length === 0;
}

/**
 * The presets: a button per example of each loaded package. A package that did not load lists none.
 * @param {any} box @param {{ packages: Array<{ name: string, loaded: { examples?: string[] } }> }} loaded
 * @param {(pkg: string, example: string) => unknown} open
 */
export function fillPresets(box, loaded, open) {
  const items = loaded.packages.flatMap((p) => (p.loaded.examples ?? []).map((ex) => ({ pkg: p.name, ex })));
  fill(box, items.length ? items.map(({ pkg, ex }) => h("button", { class: "btn sm", title: `load ${pkg}/${ex} alone`, onclick: () => open(pkg, ex) }, `${pkg}/${ex.replace(/^examples\//, "")}`)) : h("span", { class: "dim" }, "none: load a package"));
}

/**
 * The rows that are of the loaded packages' versions (Presets, Tests): `draw` for another workbench, `follow` after a
 * change of the text, which draws them again only when a package edit, or its undo, put other versions in force.
 * @template {{ given: object }} L @param {Record<string, (loaded: L) => void>} rows
 */
export function createPackageRows(rows) {
  /** @type {object | null} */
  let given = null;
  /** @param {L} loaded */
  const draw = (loaded) => { given = loaded.given; for (const row of Object.values(rows)) row(loaded); };
  return { draw, follow: (/** @type {L} */ loaded) => { if (loaded.given !== given) draw(loaded); } };
}

/** What was last drawn into each controls box. @type {WeakMap<object, { session: object, forms: string }>} */
const drawn = new WeakMap();

/**
 * The generated controls view: a form per Control the session lists, drawn again when the forms differ (an edited text
 * can leave a Control's target out, which draws it disabled: H011) and left alone, focus and all, when they do not.
 * A drawing releases the keys a focused text field held: that field is gone. True when it drew.
 * @param {any} box @param {{ forms: () => any[], page: { focus: (name: string | null) => unknown } }} session @param {(form: any) => any} draw  one form's element
 */
export function fillControls(box, session, draw) {
  const forms = session.forms();
  const key = JSON.stringify(forms);
  const last = drawn.get(box);
  if (last && last.session === session && last.forms === key && box.children.length === forms.length) return false;
  drawn.set(box, { session, forms: key });
  session.page.focus(null);
  fill(box, forms.map(draw));
  return true;
}

/**
 * The line of keys beside the forms: each keyed Control by its label (else its page name) and its codes, a part's own
 * with its part named, since two parts' Controls may share a label.
 * @param {any[]} forms  the session's
 */
export const keysText = (forms) => forms.map((f) => {
  if (!Object.keys(f.keys ?? {}).length && !Array.isArray(f.keys)) return null;
  const whose = f.sharedBy?.join(" + ") ?? f.part;
  return `${f.label ? `${whose ? `${whose} ` : ""}${f.label}` : f.name}: ${JSON.stringify(f.keys)}`;
}).filter(Boolean).join(" · ");
