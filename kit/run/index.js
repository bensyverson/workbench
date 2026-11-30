// kit/run: the scheduler. createRun runs kit/workbench's composed record on one workbench time with exact rational
// instants, wire order within an instant, Events delivered exactly once and in order, conversions applied as values
// cross, rebuilds between instants (keyed by kit/build), checkpoints and rewind; createDriver is the real-time
// driver; replay checks a run's log against its state hashes. README.md is the spec; no Node built-ins.

export { createRun } from "./scheduler.js";
export { createDriver } from "./driver.js";
export { replay } from "./replay.js";
export { RUN_CODES, RunError } from "./codes.js";
export { carry } from "./carry.js";
export { slowdowns, INPUT_KINDS, EDITED_TEXT } from "./log.js";
export { controlRangeProblem, controlSeamProblem, controlInputProblem, TEXT_MAX } from "./control-input.js";
