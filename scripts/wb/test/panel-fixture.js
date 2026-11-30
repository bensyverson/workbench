// examples/survey with a panel planted on its tally (no game), as wb's tests hand it to kit/wb or write it to disk.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../pkg/dir.js";
import { withPanel } from "../../../kit/page/host/fixtures/panel-fixture.js";

const SURVEY = fileURLToPath(new URL("../../../examples/survey/", import.meta.url));
const NAMES = ["diagnostics", "rover", "site", "tally"];

/**
 * The survey with `text` as its tally's panel, `log.view.list`, placed where the controls were.
 * @param {string} text @returns {Promise<import("../../../kit/wb/open.js").Source>}
 */
export async function surveyWithPanel(text) {
  const packages = Object.fromEntries(NAMES.map((n) => [n, readPackageDir(`${SURVEY}${n}`)]));
  packages.tally = await withPanel(packages.tally, { ui: "tally.ui.js", text });
  const glue = readFileSync(`${SURVEY}workbench.js`, "utf8").replace('{ share: 1, cell: "controls" }', "{ share: 1, cell: log.view.list }");
  return { glue: { path: "workbench.js", text: glue }, packages, roots: Object.fromEntries(NAMES.map((n) => [n, n])) };
}
