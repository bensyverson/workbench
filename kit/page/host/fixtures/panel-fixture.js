// Panels planted in packages that are no game, for Node tests: examples/survey's tally (a count of finds) gets a panel
// that reads it, and examples/render's board (a title, a gain, a toggle, a choice) gets one that sends. Like
// render-fixture.js it reads no files: a test reads the folders and hands the files in.

import { hashText, MANIFEST_PATH } from "../../../package/index.js";
import { plant } from "./render-fixture.js";

/** The file the planted panel is. */
export const PANEL_FILE = "panel.js";

/**
 * A package's files with a panel view added: its file, and the view's line in the UI.
 * @param {Record<string, string | Uint8Array>} files @param {{ ui: string, view?: string, text: string }} panel  `ui` the UI module's path, `text` the panel's module
 * @returns {Promise<Record<string, string | Uint8Array>>}
 */
export async function withPanel(files, { ui, view = "list", text }) {
  const planted = await plant(files, ui, (t) => t.replace("views: {", `views: {\n    ${view}: { panel: "./${PANEL_FILE}", label: "List" },`));
  const manifest = JSON.parse(String(planted[MANIFEST_PATH]));
  manifest.modules = [...(manifest.modules ?? []), PANEL_FILE];
  manifest.files[PANEL_FILE] = await hashText(text);
  return { ...planted, [PANEL_FILE]: text, [MANIFEST_PATH]: `${JSON.stringify(manifest, null, 2)}\n` };
}
