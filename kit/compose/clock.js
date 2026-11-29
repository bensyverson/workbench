// A run's clock source: what moves workbench time (project/2026-11-29-view-contract-draft.md, "Clocks"). A glue
// declares it with `.clock(<source>)`, the composed record carries it as `clock`, and kit/run and a host read it there:
// neither infers it. `display` is a display's frames (requestAnimationFrame in a browser, each frame logged); `none`
// is no clock at all: time moves only when an input arrives, so every part steps on demand. An audio device's clock is
// designed and not built, so it is refused by name (S122), not offered.

/** The clock sources a glue may declare. */
export const CLOCKS = Object.freeze({ display: /** @type {const} */ ("display"), none: /** @type {const} */ ("none") });
/** @typedef {typeof CLOCKS[keyof typeof CLOCKS]} ClockSource */

/** The clock of a glue that declares none: every glue written before the verb ran on display frames. */
export const CLOCK_DEFAULT = CLOCKS.display;

/** Clock sources the view contract designs and the kit does not build: named so the refusal can say so. */
const DESIGNED = Object.freeze(["audio"]);

/** @param {unknown} v @returns {v is ClockSource} */
export const isClock = (v) => typeof v === "string" && Object.hasOwn(CLOCKS, v);

/** Whether a value names a clock source that is designed and not built. @param {unknown} v */
export const isDesignedClock = (v) => typeof v === "string" && DESIGNED.includes(v);
