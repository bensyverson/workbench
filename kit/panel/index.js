// kit/panel: a panel is a pure function `layout(snapshot, ui)` that returns a tree of boxes; the kit solves where
// each box goes, says what does not fit, and draws a picture of it with no browser (README.md).

export { ui, isPanelNode, sendsOf } from "./ui.js";
export { solve, inspect } from "./solve.js";
export { report } from "./report.js";
export { picture, PALETTE } from "./picture.js";
export { COLORS } from "./props.js";
export { PANEL_CODES } from "./codes.js";
export * as pieces from "./pieces.js";
