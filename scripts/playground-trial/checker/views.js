// What a leg's views show, as text: the checker runs no browser, so it calls each view's render or layout on the
// snapshot the session hands it, as the page's load check does, and reads the strings. A custom element is not run.

import { loadRenders, renderViews } from "../../../kit/page/host/view-check.js";
import { loadPanels, panelViews } from "../../../kit/page/host/panel-check.js";
import { ui } from "../../../kit/panel/index.js";
import { ENV } from "./env.js";

/** @param {unknown} v @param {string[]} out */
function strings(v, out) {
  if (typeof v === "string") out.push(v);
  else if (Array.isArray(v)) for (const x of v) strings(x, out);
  else if (v !== null && typeof v === "object") for (const x of Object.values(v)) strings(x, out);
}

/** Markup as the text a person reads. @param {string} markup */
const textOfMarkup = (markup) => markup.replace(/<[^>]*>/g, " ").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");

/**
 * @param {any} loaded @param {{ session: any, part: string }} play
 * @returns {Promise<{ text: () => string, markups: () => string[], shown: string[] }>}
 */
export async function viewsOf(loaded, play) {
  const { renders } = await loadRenders(loaded, ENV.importUrl);
  const { panels } = await loadPanels(loaded, ENV.importUrl);
  const renderKeys = renderViews(loaded).filter((v) => v.part === play.part && Object.hasOwn(renders, v.key));
  const panelKeys = panelViews(loaded).filter((v) => v.part === play.part && Object.hasOwn(panels, v.key));
  const shown = [...renderKeys, ...panelKeys].map((v) => v.key);
  /** The text of every view, from the snapshots the session holds now. */
  const each = () => {
    /** @type {string[]} */
    const markups = [];
    /** @type {string[]} */
    const texts = [];
    for (const v of renderKeys) {
      const snap = play.session.viewSnapshot(v.part, v.view);
      if (!snap) continue;
      try { const m = String(renders[v.key](snap)); markups.push(m); texts.push(textOfMarkup(m)); } catch { /* a view that throws shows nothing; the kit's load check says so */ }
    }
    for (const v of panelKeys) {
      const snap = play.session.viewSnapshot(v.part, v.view);
      if (!snap) continue;
      try {
        /** @type {string[]} */
        const found = [];
        strings(/** @type {any} */ (panels[v.key].layout)(snap, ui), found);
        texts.push(found.join("\n"));
      } catch { /* as above */ }
    }
    return { markups, texts };
  };
  return { text: () => each().texts.join("\n"), markups: () => each().markups, shown };
}
