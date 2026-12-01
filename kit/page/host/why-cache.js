// The why text is a function of the run's build events (and the log up to them), so a host asks for it every draw and
// it is built when a build was added or taken off, not once a frame: building it copies the whole input log.

/**
 * @param {{ builds: readonly object[], why: (part?: string, since?: unknown) => string }} run
 * @returns {(part?: string, since?: unknown) => string}  a call naming a part or a time is built each time
 */
export function whyCache(run) {
  /** @type {{ count: number, last: object | undefined, text: string } | null} */
  let kept = null;
  return (part, since) => {
    if (part !== undefined || since !== undefined) return run.why(part, since);
    const count = run.builds.length, last = run.builds[count - 1];
    // a rewind that drops a build and a rebuild that adds another leave the count as it was; the last event is new
    if (kept && kept.count === count && kept.last === last) return kept.text;
    const text = run.why();
    kept = { count, last, text };
    return text;
  };
}
