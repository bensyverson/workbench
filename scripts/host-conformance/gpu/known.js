// Cases that fail on the Chrome engine of the shared driver but are recorded here instead of failing the suite, each with the
// leaf that tracks it. A record is printed (`known: ...`) and does not fail the test; a case that now passes makes the record
// stale and the test says so. Keyed by case name. WB_GPU_CHROME_STRICT=1 fails on them too. Empty: no case was recorded yet.

/** @type {Map<string, { leaf: string, why: string }>} */
export const KNOWN = new Map([]);
