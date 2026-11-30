// The built legs' three tasks, as data: the paper dogfood's tasks, with real packages to compose and a package folder
// to write.

import { TASKS as PAPER } from "../tasks.js";

/**
 * `kind`: whether the leg writes a workbench file or a package. `given`: the packages in its folder. `files`: what it
 * must hand in beside REPORT.md.
 * @typedef {{ kind: "composing" | "authoring", files: string[], given: string[], sections: string[] }} Task
 */

/** Given packages the holder dogfood built, taken unchanged; the rest are in packages/. */
export const FROM_HOLDER = ["tone", "drums"];

/** @type {Record<"studio" | "press" | "gauge", Task>} */
export const TASKS = {
  studio: { kind: "composing", files: ["workbench.js"], given: PAPER.studio.packages, sections: PAPER.studio.sections },
  press: { kind: "composing", files: ["workbench.js"], given: PAPER.press.packages, sections: PAPER.press.sections },
  gauge: {
    kind: "authoring",
    files: ["wb-package.json", ...PAPER.gauge.files].map((f) => `gauge/${f}`),
    given: [],
    sections: PAPER.gauge.sections,
  },
};
