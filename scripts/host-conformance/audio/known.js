// Disagreements the first run found, each with the leaf that tracks it. A record is printed (`known: ...`) and does not fail
// the test, so the prerelease suite stays green; a fixed browser makes the record stale and the test says so. Keyed
// `<check>/<variant or fixture>/<engine>`. WB_AUDIO_STRICT=1 fails on them too.

/** @type {Map<string, { leaf: string, why: string }>} */
export const KNOWN = new Map([]);
