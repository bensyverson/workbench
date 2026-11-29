// The kit's core IR: types, a text listing, and the type operations lowering and
// emitters share. The node shapes are in ir.d.ts.

export { printKernel } from "./print.js";
export { formatJSON } from "./json.js";
export { verify, VERIFY_CODES } from "./verify.js";
export { showType, sameType, assignable, join, strictJoin, optional, unify, substitute, GROWABLE_MAX, growable, holdsGrowable } from "./types.js";
export { trapError, TRAP_SOURCE, DEFAULT_BUDGET } from "./trap.js";
