// A play session on a loaded leg: the page's session (kit/page/host's own), the task's text Control and its value
// outputs. Shared pieces (the Node side of the page, loading a leg folder) come from scripts/playground-trial/checker.

import { drivenSession } from "../../playground-trial/checker/env.js";
import { TASKS } from "./spec.js";

/**
 * @typedef {{ problem: string | null, part: string, send: (text: string) => void, read: () => Record<string, any>, state: () => any, stopped: () => { code: string, message: string } | null, session: any }} Play
 * @param {any} loaded the leg, loaded @param {"p" | "g"} task @returns {Play}
 */
export function openRun(loaded, task) {
  const spec = TASKS[task];
  const { session, frames } = drivenSession(loaded);
  frames(3);
  /** @type {any[]} */
  const list = session.page.controls();
  const control = list.find((c) => c.name === spec.control && c.kind === "text");
  const problem = control ? null : `the page has no text Control named ${spec.control}${list.some((c) => c.name === spec.control) ? ` (there is one, of kind ${list.find((c) => c.name === spec.control).kind})` : `; its Controls are ${list.map((c) => `${c.name} (${c.kind})`).join(", ") || "none"}`}`;
  const part = control?.part ?? "";
  return {
    problem, part, session,
    send: (text) => { session.control(spec.control, { value: text }); frames(3); },
    read: () => {
      /** @type {Record<string, any>} */
      const out = {};
      for (const name of Object.keys(spec.outputs)) { try { out[name] = session.page.run.output(part, name); } catch { out[name] = undefined; } }
      return out;
    },
    state: () => session.page.run.state(part),
    stopped: () => {
      const s = session.page.run.stopped(part);
      if (!s) return null;
      const d = session.page.run.diagnostics.findLast((/** @type {any} */ x) => x.severity === "error");
      return { code: s.code, message: d?.message ?? "no message" };
    },
  };
}
