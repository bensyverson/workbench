// A cap on how often something may be restarted: at most `cap` times in any `windowMs`. The page keeps one for the core's
// panics and one for the run worker's watchdog losses, which are at least `WATCHDOG_MS` apart and so need a wider window.

/**
 * @param {number} cap how many restarts the window admits
 * @param {number} windowMs the window, in milliseconds
 * @returns {{ admit: (t: number) => boolean }} `admit(t)` records a restart at `t` and says whether it is within the cap
 */
export function createCap(cap, windowMs) {
  /** @type {number[]} */
  let times = [];
  return {
    admit(t) {
      times = times.filter((r) => t - r < windowMs);
      const over = times.length >= cap;
      times.push(t);
      return !over;
    },
  };
}
