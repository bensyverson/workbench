// Disagreements with the page's promise that the first run found, recorded so the prerelease suite stays green while a leaf holds
// the fix. A record is stale the moment the page does what the promise says: the test then fails, naming the record, so it is
// removed with the fix. `WB_BOOT_STRICT=1` ignores the records (the findings red).

/** @typedef {import("./corrupt.js").Damage} Damage */

/**
 * Damage the page answers with a blank root (no message, no console error) in both browsers, though web/boot.js promises
 * "The page could not start: ...". Empty since leaf ykJ6F5: `startCore` (web/host.js) reads the boot answer's trap and
 * throws it, and both browsers show the engine's reason.
 * @type {ReadonlyMap<Damage, string>}
 */
export const BLANK = new Map();
