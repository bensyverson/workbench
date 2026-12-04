// The Definition API: `defineDialect` says what a Domain Language means, `defineGrammar` how a Program
// is written; the kit generates the builder, its diagnostics and the lowering of every Runtime Lambda.
// The spec is scripts/define-trial/docs/api-draft.md; README.md says what is built.

export { defineDialect, DefinitionError } from "./dialect.js";
export { defineGrammar, BuildError } from "./grammar.js";
export { defineUI, isUI } from "./ui.js";
export { defineTool, isTool } from "./tool.js";
export { tabs, split, stack, isLayout, GENERATED_VIEWS } from "./ui/layout.js";
export { SHELL_TAG, VIEW_FITS, VIEW_HITS } from "./ui/elements.js";
export { CONTROL_KINDS } from "./ui/controls.js";
export { siteOf, fileSiteOf } from "./sites.js";
export { overriddenBy, noteOverridden, followOverrides, overridesLost } from "./follow.js";
export { framesFor } from "./port-lower.js";
export { defineRuntime, isRuntime, clockOf } from "./runtime.js";
export { DEFINE_CODES, BUILD_CODES, UI_CODES, UI_VIEW_CODES, didYouMean } from "./codes.js";
export { vector, scalar, exact, tolerance, list, opt, struct, union, enumOf, object, name, ref, data, lambda, rest, oneOf, recordOf, listOf, program, handle } from "./tags.js";
export { seamProblem } from "./programs.js";
export { run, needsRebuild, bindingText } from "./params.js";
export { KIT_VERSION } from "./version.js";
export { isHandle } from "./handles.js";
export { dataFiles, DATA_KINDS } from "./data-files.js";
export { withScope, moduleScope, helperSources, helperPlaces, SCOPE_EXPORT } from "./module-scope.js";
export { scanHandleTests } from "./handle-reads.js";
