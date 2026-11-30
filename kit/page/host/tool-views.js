// A tool's views on the page (kit/define's defineTool): each placed one is its panel's `layout` in the kit's panel
// element, handed the facts its tool reads whenever they differ, and what a press asks goes to the Core's one `act`.
// A tool is outside workbench time: no session, no frame of the run, nothing logged. A view that fails says so in its
// place and is listed once for the page it is on, so a tool that is handed its own failure cannot loop; the page's own
// diagnostics list, which no tool draws, still shows everything.

import { h, fill } from "./dom.js";
// defines <wb-panel>, which a tool's view is mounted in
import "../../view/panel-shell.js";
import { PANEL_TAG } from "../../view/tag.js";

/** @import { ToolLeaf } from "../../workbench/types.js" */
/** @import { Tool } from "../../define/define.js" */
/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix?: string }} Refusal */

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));
const LAYOUT_FIX = "export function layout(snapshot, ui) { return ui.col({}, <node>); }";

/**
 * @param {{
 *   facts: (reads: readonly string[]) => object,
 *   toolOf: (leaf: ToolLeaf) => Tool | null,
 *   moduleUrl: (leaf: ToolLeaf) => { url: string | null, why?: string },
 *   importModule: (url: string) => Promise<any>,
 *   act: (tool: { name: string, view: string, acts: readonly string[] }, action: string, data: unknown) => unknown,
 *   listed: (refusals: Refusal[]) => void,
 *   frame: (fn: () => void) => unknown,
 *   live: () => boolean,
 * }} o  the Core's `facts`, `act` and `listedOnce`; `toolOf` the tool whose view a leaf places; `frame` asks for the
 *   next display frame; `live` false once the page these views were made for is gone
 */
export function createToolViews(o) {
  /** Each placed view that has an element. @type {Array<{ slot: any, el: any, tool: Tool, address: string, reported: boolean }>} */
  const mounted = [];
  let asked = false;

  /** What its place says of a view that failed. @param {any} slot @param {string} address */
  const saySlot = (slot, address) => fill(slot, h("p", { class: "dim" }, `${address} failed: see the diagnostics`));
  /** @param {string} address @param {string} why @param {string} fix @returns {Refusal} */
  const failure = (address, why, fix) => ({ code: "H015", severity: "error", message: `${address} ${why}; its place says so, and the page's diagnostics list still shows every diagnostic`, fix });

  function flush() {
    asked = false;
    if (!o.live()) return;
    for (const v of mounted) {
      try {
        // in the page before it is handed anything, so it has a size to lay out in
        if (v.el.parentNode !== v.slot) fill(v.slot, v.el);
        v.el.snapshot = o.facts(v.tool.reads);
      } catch (e) {
        saySlot(v.slot, v.address);
        // once: what follows from listing it is a list that differs, which the view is handed and may fail on again
        if (v.reported) continue;
        v.reported = true;
        o.listed([failure(v.address, `threw when it was handed its facts: ${messageOf(e)}`, /** @type {any} */ (e)?.fix ?? LAYOUT_FIX)]);
      }
    }
  }
  /** The facts may differ: each view is handed them again on the next display frame. */
  function update() {
    if (asked) return;
    asked = true;
    o.frame(flush);
  }

  /** The place of one view, with its element once its module has loaded. @param {ToolLeaf} leaf */
  function place(leaf) {
    const address = `${leaf.tool}.view.${leaf.view}`;
    const slot = h("div", { class: "view-slot tool", "data-view": address }, h("span", { class: "dim" }, `loading ${leaf.label}…`));
    /** @param {string} why */
    const failed = (why) => { saySlot(slot, address); o.listed([failure(address, why, LAYOUT_FIX)]); };
    const tool = o.toolOf(leaf);
    const { url, why } = o.moduleUrl(leaf);
    if (!tool) failed("is a tool's view that no package here declares");
    else if (!url) failed(why ?? `has no module ${leaf.panel} in its package`);
    else {
      o.importModule(url).then((/** @type {any} */ mod) => {
        if (!o.live()) return;
        if (typeof mod?.layout !== "function") return failed(`has a panel file, ${leaf.panel}, that exports no layout function`);
        const el = /** @type {any} */ (document.createElement(PANEL_TAG));
        el.layout = mod.layout;
        el.addEventListener("wb-act", (/** @type {any} */ ev) => {
          if (o.live()) o.act({ name: tool.name, view: leaf.view, acts: tool.acts }, String(ev.detail?.act), ev.detail?.with);
        });
        for (const type of ["wb-control", "wb-param", "wb-edit"]) {
          el.addEventListener(type, () => { if (o.live()) o.listed([{ code: "H018", severity: "error", message: `${address} sent ${type}, and a tool has no part to take it`, fix: 'send { act: "<action>", with: <data> }, or no send' }]); });
        }
        mounted.push({ slot, el, tool, address, reported: false });
        fill(slot, el);
        update();
      }).catch((e) => { if (o.live()) failed(`has a module, ${leaf.panel}, that did not load: ${messageOf(e)}`); });
    }
    return slot;
  }

  return { place, update };
}
