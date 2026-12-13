// One fixture, prepared: its Program written and run in the core (`names`, then the answers at every point), its page bundled, and
// the pieces the comparison needs. Nothing here touches a browser.

import { join } from "node:path";
import { ROOT } from "../page.js";
import { bundlePage, coreAnswers, writeProgram } from "./headless.js";
import { samplePoints, coreQueries } from "./points.js";
import { Scene, program } from "./scene.js";

/**
 * @typedef {import("./headless.js").Point} Point
 * @typedef {import("./fixtures.js").Fixture} Fixture
 * @typedef {{
 *   fixture: Fixture,
 *   tab: string,
 *   root: string,
 *   where: import("./headless.js").Where,
 *   source: string,
 *   controls: readonly string[],
 *   samples: Point[],
 *   core: Map<string, string>,
 *   landed: import("./headless.js").Landed[],
 *   refused: Set<string>,
 *   html: string,
 *   what: (answer: string) => string,
 * }} Prepared
 */

/**
 * @param {string} wb the `wb` binary
 * @param {Fixture} fixture
 * @returns {Promise<Prepared>}
 */
export async function prepare(wb, fixture) {
  const scene = new Scene();
  const stack = fixture.stack;
  const source = stack ? "" : program(fixture.scene?.(scene) ?? []);
  const written = stack ? null : writeProgram(fixture.name, source);
  try {
    /** @type {import("./headless.js").Where} */
    const where = stack
      ? { file: join(ROOT, stack.dir, stack.file), packages: stack.packages.map((p) => join(ROOT, stack.dir, p)), pane: stack.pane, readout: stack.readout, unit: stack.unit }
      : { file: written?.file ?? "", pane: "board", readout: "readout", unit: 1 };
    const { names } = await coreAnswers(wb, where, []);
    // `names` speaks in the view's units; everything here is in pixels
    const landed = names.landed.map((l) => ({ ...l, at: { x: l.at.x * where.unit, y: l.at.y * where.unit } }));
    const samples = samplePoints(landed.map((l) => l.at));
    const { answers: core } = await coreAnswers(wb, where, coreQueries(samples));
    const html = await bundlePage(wb, where);
    const controls = stack ? stack.labels : scene.controls;
    const refused = new Set((fixture.refuses ?? []).map((what) => {
      const i = controls.indexOf(what);
      if (i < 0) throw new Error(`${fixture.name}: refuses names "${what}", which is no control of the scene`);
      return `e${i}`;
    }));
    /** @param {string} answer */
    const what = (answer) => (/^e\d+$/.test(answer) ? (controls[Number(answer.slice(1))] ?? answer) : answer);
    return { fixture, where, tab: stack ? stack.tab : where.pane, root: stack ? "svg[viewBox]" : "svg", source, controls, samples, core, landed, refused, html, what };
  } finally {
    written?.dispose();
  }
}
