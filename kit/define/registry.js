// What a builder's package told it when its modules loaded: its UI (defineUI) and its runtime (defineRuntime), for
// the kit's own reads (held.js). Kept by the builder's `lower`, as its views are (handles.js), so two builders over
// one definition stay apart; the latest call of each is the one in force.

/** @import * as T from "./define.js" */
/** @import { Runtime } from "./runtime.js" */

/** @type {WeakMap<object, { ui: T.UI | null, runtime: Runtime | null }>} */
const REGISTERED = new WeakMap();

/** What a builder has registered, null where nothing. @param {object} grammar  the builder's `lower` */
export const registeredFor = (grammar) => REGISTERED.get(grammar) ?? { ui: null, runtime: null };

/** Puts one thing in force for a builder. @param {object} grammar  the builder's `lower` @param {{ ui?: T.UI, runtime?: Runtime }} what */
export const register = (grammar, what) => { REGISTERED.set(grammar, { ...registeredFor(grammar), ...what }); };
