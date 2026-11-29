// The Node side of the workbench page, for the Lens Bench trial's checker: kit/page/host's loader env (modules from
// data: URLs, kit/define and kit/compose by file URL), a Canvas 2D stub, and a host session (kit/page/host's own
// createSession, which the page runs) driven frame by frame. It decides nothing: loading, building, running, Grips,
// Controls and drawing are the kit's and the host's own code.

import { createSession } from "../../../kit/page/host/session.js";

const kit = (/** @type {string} */ p) => new URL(`../../../kit/${p}`, import.meta.url).href;

/** @type {import("../../../kit/page/host/load.js").LoadEnv} */
export const ENV = {
  urls: { define: kit("define/index.js"), compose: kit("compose/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
};

/** The checker's frame length: 60 frames a second. */
export const FRAME_MS = 1000 / 60;

/** The stub canvas's size in pixels, about a laptop page's stage. */
export const CANVAS = Object.freeze({ width: 960, height: 640 });

/** A Canvas 2D context that draws nothing and counts each call by name. */
export function stubContext() {
  /** @type {Record<string, number>} */
  const calls = {};
  const target = { calls, canvas: { width: CANVAS.width, height: CANVAS.height } };
  return new Proxy(target, {
    get(t, k) {
      if (k in t) return /** @type {any} */ (t)[k];
      return (/** @type {any[]} */ ..._args) => { calls[String(k)] = (calls[String(k)] ?? 0) + 1; return { width: 8 }; };
    },
    set() { return true; },
  });
}

/**
 * A host session on what kit/page/host's loader made, with its frames under the caller's control, started and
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
    context: /** @type {any} */ (stubContext()),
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
