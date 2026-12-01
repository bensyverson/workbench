// What a rebuild gives back to a part it restarts: each state Control's last applied record. A rebuild that changes a
// part's key reruns init, which resets whatever the part derived from its Events; a typed word is the person's
// intent, not state init derives, so the rebuilt part is sent it again, on the wire a live record takes. The held value
// is read from the input log (the entries applied before the rebuild), so it needs no state of its own: a replay of the
// log, a rewind and a fork all find it as the live run did.

import { fillDefaults } from "../seam/index.js";
import { PAGE } from "../workbench/page.js";

/** @import { Part } from "./part.js" */
/** @import { Wire } from "./wires.js" */
/** @import { Entry } from "./log.js" */

/**
 * A page control input's record as a wire carries it: a record Control's seam is an input's own, defaults and all,
 * so the log holds what was sent and it is filled here. @param {Entry} e @param {Record<string, any>} pageControls @param {Map<string, any>} controlSeams
 */
export function controlRecord(e, pageControls, controlSeams) {
  const name = /** @type {string} */ (e.name);
  return pageControls[name]?.kind === "record" ? fillDefaults(controlSeams.get(name).of, e.value) : e.value;
}

/**
 * @param {object} deps
 * @param {Entry[]} deps.inputs @param {Wire[]} deps.wires @param {boolean} deps.hasPage
 * @param {Record<string, any>} deps.pageControls @param {Map<string, any>} deps.controlSeams
 * @param {ReturnType<typeof import("./delivery.js").createDelivery>} deps.delivery
 */
export function createHeld({ inputs, wires, hasPage, pageControls, controlSeams, delivery }) {
  /**
   * Sends the part its state Controls' last records again, at `T`: one per wire (per key on a keyed Control), in the
   * order they were first sent. Only a state Control holds a value; a press or a release (delta) is a trigger and is
   * not sent again. A wire on an input the new record lacks is skipped (the part has no such input, and what is gone
   * is gone); a wire with a record waiting already has the newer one coming. A record's type needs no check: the
   * rebuild's plan already carries the Control's seam onto the new input's, or the rebuild would have failed.
   * @param {Part} p @param {import("../define/rational.js").Q} T @param {number} input  the log position of the rebuild, before which an entry was applied
   */
  function redeliver(p, T, input) {
    if (!hasPage) return;
    const held = wires.filter((w) => w.fromPage && w.records === "state" && w.to.part === p.name && !w.queue.length && p.compiled.ports.in[w.to.port]);
    if (!held.length) return;
    /** @type {Map<string, { w: Wire, value: unknown }>} */
    const last = new Map();
    // newest first, so the first found for a wire (and key) is its last; a wire is done once found (unkeyed)
    for (let i = input - 1; i >= 0; i--) {
      const e = inputs[i];
      if (e.kind !== "control" || e.part !== PAGE) continue;
      for (const w of held) {
        if (w.from.port !== e.name) continue;
        const id = `${w.index}:${w.keyed ? JSON.stringify(/** @type {any} */ (e.value)?.key ?? null) : ""}`;
        if (!last.has(id)) last.set(id, { w, value: controlRecord(e, pageControls, controlSeams) });
      }
    }
    for (const { w, value } of [...last.values()].reverse()) delivery.deliver(w, [value], T);
  }

  return { redeliver };
}
