// The Controls each view may play (issue 0LzVlH; the workbench-as-a-Dialect spike, Rulings 1): a view reaches only
// its own part's Controls, each by the name its part's UI declares, and this table says which page Control that name
// plays. It is computed once, at composition, from the parts' UIs and the wires that built, and the composed record
// carries it as `viewControls`: a host looks a view's event up here and derives its answer from nothing else (the page's own Controls list is still a second gate after it, never a looser one).
//
// For one Control a part's UI declares:
//   a part-local one (with `to` and no Event input)   plays `<part>.<control>`; it needs no wire
//   a part's own with an Event input (automatic,      plays `<part>.<control>`, once a wire takes it from the page
//     keyed, or named by its own page name)
//   a shared one                                      plays `<control>`, once a wire carries it to this part
// and null otherwise: declared, and taken away by the workbench file (its input hidden, or fed by another wire), so a
// host drops what a view sends to it. A name the table lacks is not the part's, and is refused.

import { PAGE, isScoped, scopedName } from "./page.js";

/** One view's Controls: each name its part's UI declares, with the page Control it plays, or null when no wire carries it. @typedef {Record<string, string | null>} Reach */
/** Each view's Controls, by the view's address, `<part>.view.<view>`. @typedef {Record<string, Reach>} ViewControls */

/** A view's address in the table, as its handle prints. @param {string} part @param {string} view */
export const viewAddress = (part, view) => `${part}.view.${view}`;

/**
 * @param {Array<{ name: string, ui: any }>} parts  the user parts that have a UI, in composition order
 * @param {Array<{ from: string, to: string }>} wires  the wires that built, as the record writes them; none when no
 *   page is composed, since a `page.out.` end is then a part a person named page
 * @returns {ViewControls}
 */
export function viewControls(parts, wires) {
  const out = `${PAGE}.out.`;
  /** @type {ViewControls} */
  const table = {};
  for (const p of parts) {
    const views = Object.keys(p.ui.views ?? {});
    if (!views.length) continue;
    /** @type {Reach} */
    const reach = {};
    for (const [n, c] of Object.entries(/** @type {Record<string, any>} */ (p.ui.controls ?? {}))) {
      const own = scopedName(p.name, n);
      // only a part with that Control as its own has a wire from `<part>.<control>`, a shared one's copy included
      if (c.local || wires.some((w) => w.from === out + own)) reach[n] = own;
      else if (isScoped(c.decl ?? {})) reach[n] = null;
      else reach[n] = wires.some((w) => w.from === out + n && w.to.startsWith(`${p.name}.in.`)) ? n : null;
    }
    for (const v of views) table[viewAddress(p.name, v)] = { ...reach };
  }
  return table;
}

/**
 * The Controls a view of `part` may play: `view`'s when it is named, else the part's first view's (every view of one
 * part has the same today), or null for a part with no view in the table.
 * @param {ViewControls | undefined} table @param {string} part @param {string} [view] @returns {Reach | null}
 */
export function reachOf(table, part, view) {
  if (!table) return null;
  if (view !== undefined) return Object.hasOwn(table, viewAddress(part, view)) ? table[viewAddress(part, view)] : null;
  const prefix = `${part}.view.`;
  const key = Object.keys(table).find((k) => k.startsWith(prefix));
  return key === undefined ? null : table[key];
}
