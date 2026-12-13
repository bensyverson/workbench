// Disagreements with the page's promise that the first run found, recorded so the prerelease suite stays green while a leaf holds
// the fix. A record is stale the moment the page does what the promise says: the test then fails, naming the record, so it is
// removed with the fix. `WB_BOOT_STRICT=1` ignores the records (the findings red).

/** @typedef {import("./corrupt.js").Damage} Damage */

/**
 * Damage the page answers with a blank root (no message, no console error) in both browsers, though web/boot.js promises
 * "The page could not start: ...": a gzip stream that inflates to bytes the engine refuses (not wasm, or half of it). The editor
 * core's worker answers its boot call with a trap, `startCore` (web/host.js) does not read it, and the page goes on with no core.
 * @type {ReadonlyMap<Damage, string>}
 */
export const BLANK = new Map([
  ["bad-magic", "a gzipped core that is not wasm leaves a blank page, no message (leaf ykJ6F5)"],
  ["truncated", "a gzipped core cut in half leaves a blank page, no message (leaf ykJ6F5)"],
]);
