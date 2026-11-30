#!/usr/bin/env node
// wb: the terminal face of kit/wb. This file prints and exits; args.js reads argv, worker.js reads the files and
// plays, and every decision about a workbench is the library's.

import { Worker } from "node:worker_threads";
import { failure } from "../../kit/wb/format.js";
import { asked } from "./args.js";
import { failed } from "./answer.js";

/** How long past its guard a play is given to cut itself, with its report, before its thread is ended without one. */
const GRACE_MS = 2000;

/** @typedef {import("./answer.js").Answer} Answer */

/** @param {import("./args.js").Request} request @returns {Promise<Answer>} */
function onThread(request) {
  return new Promise((resolve) => {
    const worker = new Worker(new URL("./worker.js", import.meta.url), { workerData: request, stdout: true });
    worker.stdout.pipe(process.stderr, { end: false });
    /** @param {Answer} answer */
    const done = (answer) => {
      clearTimeout(timer);
      worker.removeAllListeners("exit");
      // a turn first, so what the thread printed arrives; then it is ended, whatever it left running
      setImmediate(() => { worker.terminate(); resolve(answer); });
    };
    const timer = setTimeout(() => done(failed(failure("wall_guard", `${request.verb} of ${request.target} did not return within its wall-clock guard`, "look for a loop that never ends in an init, a step or a module's top level; or raise --wall-guard <seconds>"), request.json)), request.wallGuard * 1000 + GRACE_MS);
    const internal = (/** @type {string} */ why) => done(failed(failure("internal", why, "this is a fault in the kit or in wb: report it with this message"), request.json));
    worker.once("message", done);
    worker.once("error", (e) => internal(e instanceof Error ? e.message : String(e)));
    worker.once("exit", () => internal("the play ended without a report (did a package call process.exit?)"));
  });
}

// a reader that stops early (| head) is no fault, and the status still says what was found
for (const stream of [process.stdout, process.stderr]) stream.on("error", (/** @type {NodeJS.ErrnoException} */ e) => { if (e.code !== "EPIPE") throw e; });

const what = asked(process.argv.slice(2));
const answer = "help" in what ? { stdout: what.help, stderr: "", status: 0 }
  : "bad" in what ? failed(failure("bad_request", what.bad, what.remedy), what.json)
  : await onThread(what.run);
process.stdout.write(answer.stdout);
process.stderr.write(answer.stderr);
process.exitCode = answer.status;
