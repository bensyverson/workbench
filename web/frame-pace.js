// The display frames the page sends the run worker while it asks for them (`FRAMES`), each browser frame's time to
// `live_frame` (leaf loRuJ5). One frame is in flight at a time, so a call that comes after it (an audio pull, an event)
// waits behind at most one frame. A frame's time is the whole of what it says, so a browser frame that fires while one is
// out, or while the last one's rest lasts, sends nothing, and the next sends the latest time (latest wins). The rest: after
// an answer that took `d` ms the next frame waits `d` ms more, so frames hold at most about half the worker and a slow
// machine draws less often rather than starving the sound. A frame that is cheap goes at every browser frame.

/** The longest rest after an answer: one that waited behind a build is not what a frame costs, and must not freeze the display as long again. */
export const MAX_REST_MS = 250;

/**
 * @param {{
 *   requestFrame: (cb: (wallMs: number) => void) => void,
 *   now: () => number,
 *   send: (wallMs: number) => Promise<unknown>,
 * }} hooks `requestFrame` is the browser's `requestAnimationFrame`; `send` makes the call and settles when it is answered
 */
export function createFramePace({ requestFrame, now, send }) {
  let on = false;
  let scheduled = false;
  let inFlight = false;
  /** When the next frame may go: the last answer's time plus how long it took. */
  let readyAt = -Infinity;

  function ask() {
    if (!on || scheduled) return;
    scheduled = true;
    requestFrame((wallMs) => {
      scheduled = false;
      if (!on) return;
      if (!inFlight && now() >= readyAt) void go(wallMs);
      ask();
    });
  }

  /** @param {number} wallMs */
  async function go(wallMs) {
    inFlight = true;
    const sent = now();
    try {
      await send(wallMs);
    } catch (err) {
      console.error("a display frame failed", err);
    }
    const answered = now();
    readyAt = answered + Math.min(answered - sent, MAX_REST_MS);
    inFlight = false;
  }

  return {
    /** Turns the frames on (the run asks for them) or off. @param {boolean} wants */
    set(wants) {
      on = wants;
      ask();
    },
  };
}
