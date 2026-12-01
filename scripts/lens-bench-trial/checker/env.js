// The Node side of the workbench page, for the Lens Bench Kit trial's checker: kit/core's loader env (modules from
// data: URLs, kit/define and kit/workbench by file URL) and a host session (kit/page/host's own createSession, which
// the page runs) driven frame by frame. It decides nothing: loading, building, running, Grips and Controls are the
// kit's and the host's own code.

import { createSession } from "../../../kit/page/host/session.js";
import { renderDiagnostics } from "../../../kit/page/host/view-check.js";

const kit = (/** @type {string} */ p) => new URL(`../../../kit/${p}`, import.meta.url).href;

/** @type {import("../../../kit/core/load.js").LoadEnv} */
export const ENV = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};

/** The checker's frame length: 60 frames a second. */
export const FRAME_MS = 1000 / 60;

/**
 * A host session on what kit/core's loader made, with its frames under the caller's control, started and
 * unlocked (a page whose Controls take keys starts locked until the person's first gesture).
 * @param {any} loaded  load.js's Loaded, built
 * @returns {{ session: any, frames: (n: number) => void, commits: any[] }}
 */
export function drivenSession(loaded) {
  /** @type {((ms: number) => void)[]} */
  let pending = [];
  let ms = 0;
  /** @type {any[]} */
  const commits = [];
  const session = createSession(loaded, {
    requestFrame: (/** @type {(ms: number) => void} */ cb) => { pending.push(cb); return pending.length; },
    onCommit: (/** @type {any} */ c) => { commits.push(c); },
  });
  session.page.unlock?.();
  session.start();
  /** Runs `n` frames of FRAME_MS each. @param {number} n */
  const frames = (n) => {
    for (let i = 0; i < n; i++) {
      const now = pending;
      pending = [];
      ms += FRAME_MS;
      for (const cb of now) cb(ms);
    }
  };
  frames(1);
  return { session, frames, commits };
}
