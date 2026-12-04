// The package tests of a workbench the Core holds: one run of them at a time, in slices, an abandoned one saying
// nothing.

import { runLoadedTests } from "./load.js";

/** The package tests' last run. @typedef {{ running: boolean, progress: number, abort: AbortController | null, packages: Awaited<ReturnType<typeof runLoadedTests>> }} Tests */

/** @returns {Tests} */
export const noTests = () => ({ running: false, progress: 0, abort: null, packages: [] });

/**
 * Runs every loaded package's tests into `tests`, the one that was running there given up.
 * @param {Tests} tests @param {import("./load.js").Loaded} loaded @param {import("./load.js").LoadEnv} env
 * @param {{ still: () => boolean, said: () => void, progressed: () => void }} o  `still` whether `tests` is still the
 *   workbench's; `said` tells that a run started or ended, `progressed` that one got further
 */
export async function runInto(tests, loaded, env, o) {
  tests.abort?.abort();
  const abort = new AbortController();
  Object.assign(tests, { running: true, progress: 0, abort, packages: [] });
  // an abandoned run says nothing: another run's, or another workbench's, owns the row
  const mine = () => o.still() && tests.abort === abort;
  if (mine()) o.said();
  try {
    const packages = await runLoadedTests(loaded, env, { signal: abort.signal, onProgress: (f) => { if (mine()) { tests.progress = f; o.progressed(); } } });
    if (mine()) Object.assign(tests, { progress: 1, packages });
  } finally {
    if (mine()) { Object.assign(tests, { running: false, abort: null }); o.said(); }
  }
}
