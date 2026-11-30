// kit/view: a view as a pure render function (project/2026-11-29-view-contract-draft.md, "The next iteration"). The
// parts with no DOM: the markup parser, the gesture attributes, the frame rule's landing, the patch (over the few DOM
// members it uses), the render check, the check of a panel view (kit/panel's trees) and a panel's drawing. The two elements, ./shell.js and ./panel-shell.js, only a page imports.

export { parseMarkup, printMarkup, walkMarkup } from "./markup.js";
export { gesturesOf, gestureOf, sendDetail, bindDetail, gripDetail, inputValue, inputSends, clampInput, framePoint, isNativeInput, atOf, attrName, pageAttrs, normalizeAttrs, GESTURE_ATTRS } from "./gestures.js";
export { inputStates } from "./input-states.js";
export { land, isBox } from "./land.js";
export { patch } from "./patch.js";
export { checkRender, declaredOf, DRAG_RECORD_CAP } from "./check.js";
export { dragRecord, needsTarget, fits, framedPoint, targetUnder, oversFor, createDragger, recordSchemas, DRAG_PHASES, DRAG_SLOP } from "./drag.js";
export { VIEW_CODES } from "./codes.js";
export { checkPanel, checkPreviews, checkTool, readPreviews, laidOut, PREVIEW_SIZE } from "./panel-check.js";
export { SHELL_TAG, PANEL_TAG } from "./tag.js";
export { gestureOfSend } from "./panel-gesture.js";
export { drawPanel } from "./panel-draw.js";
export { patchPanel, metaOf } from "./panel-patch.js";
export { createPanelView } from "./panel-live.js";
