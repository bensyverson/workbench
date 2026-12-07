// The page's calls on the cores, one at a time, with a gesture's previews collapsed: while a call is in flight, a newer
// preview for the same node replaces the one waiting, as the display frames do (`sendFrame` in boot.js). Only a call that
// says it `replaces` is collapsed: one whose newer value is the whole state (a range's input, a Grip's pointer move). A
// gesture whose intermediate samples are data (a key, a button's down and up, a stroke, a device feed) never says so and
// keeps every event. A commit is never dropped, and supersedes its node's waiting previews. Order is otherwise kept.
import { EVENT } from "./abi.js";

/**
 * @typedef {{ node: number, kind: number, replaces?: boolean, run: () => Promise<unknown> }} Call
 *   `run` makes the call. `replaces`: a waiting call of the same node and kind with it set is dropped for this one.
 */

export function createCoalescer() {
  /** @type {Call[]} */
  let waiting = [];
  let busy = false;

  async function drain() {
    busy = true;
    for (let call = waiting.shift(); call; call = waiting.shift()) {
      try {
        await call.run();
      } catch (err) {
        console.error("a page call failed", err);
      }
    }
    busy = false;
  }

  return {
    /** @param {Call} call */
    submit(call) {
      if (call.replaces) {
        // the newest waiting entry for this node: a preview of this kind is replaced in place; anything else it must stay behind
        for (let i = waiting.length - 1; i >= 0; i--) {
          const w = waiting[i];
          if (w.node !== call.node) continue;
          if (w.replaces && w.kind === call.kind) waiting[i] = call;
          else waiting.push(call);
          if (!busy) void drain();
          return;
        }
      } else if (call.kind === EVENT.CHANGE_VALUE) {
        waiting = waiting.filter((w) => !(w.node === call.node && w.replaces));
      }
      waiting.push(call);
      if (!busy) void drain();
    },
  };
}

/**
 * The page's two queues, one for each worker that takes calls: the editor core's (chrome events, its keys) and the run
 * worker's (a live view's events). They are separate on purpose, so a long run preview never holds up a click on the chrome.
 */
export function createQueues() {
  return { core: createCoalescer(), run: createCoalescer() };
}
