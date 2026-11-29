// kit/page: a composed run for a host page to build on. README.md is the API; no Node built-ins and no DOM: the
// host passes the frame source and the key events, and mounts the views.

export { createPage } from "./page.js";
export { examplePreset } from "./preset.js";
export { sweepRuns } from "./sweep.js";
export { runTests } from "./tests.js";
export { keyMap, keyTargets } from "./keys.js";
export { gripValue } from "./grips.js";
export { writeBack, writeBackAll, editSource, targetProblem, printNumber } from "./writeback.js";
export { createHistory } from "./history.js";
export { runAction, ACTION_BUDGET } from "./actions.js";
export { gamepadRecords, midiRecords, midiAccess } from "./devices.js";
export { PAGE_CODES, PAGE_VIEW_CODES, MAX_PAGE_DIAGNOSTICS } from "./codes.js";
