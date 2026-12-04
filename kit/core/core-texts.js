// A workbench's text as the Core holds it: its editor (editor.js), whose history moves as a text is put in force, and
// the moments of the run's timeline, each with the load and the history to show when the run is back at it. The
// workbenches, their runs and what is told of them are core.js's, which hands this what it needs of them.

import { createEditor, rebuildWith, BLAMES, TEXT_FROM } from "./editor.js";
import { reloadText, runnable } from "./load.js";
import { textFileOf } from "./text-file.js";
import { changedFiles } from "./package-files.js";

/** @import { CoreRun } from "./types.js" */
/** @import { Loaded, LoadEnv } from "./load.js" */
/** @import { Commit, TextFrom } from "./editor.js" */
/** @import { PackageSet } from "./package-files.js" */

/**
 * A workbench opened: everything that lives until another is. What an earlier one is still doing finds that it is not
 * the one in front and reaches nothing. What is in force is held once: the text and its steps by `editor`, whose
 * history moves only as a text is put in force, with `loaded` (that text's load) and `run` assigned at that same point.
 * `installs` counts the texts put in force in place, and those the run's timeline moved to.
 * The run's timeline holds the text (a text put in force in place is an entry of its log), so each text it can be
 * scrubbed to is a moment: `at` names the one shown, by the load the run was handed, and `moments` keeps, for each one
 * left, the load and the history to show again. A new run is a new timeline.
 * @template {CoreRun} S
 * @typedef {{ loaded: Loaded, editor: ReturnType<typeof createEditor> | null, installs: number, tests: import("./core-tests.js").Tests, run: S | null, frame: any, at: Loaded, moments: Map<Loaded, { loaded: Loaded, history: ReturnType<ReturnType<typeof createEditor>["snapshot"]> }> }} Workbench
 */

/** What to do about new package code refused because another workbench was opening, by where the text is from. An open
 * that succeeds starts a new history, so only a draft outlives it (the page's editor keeps one). */
const LOADING_FIX = Object.freeze({
  [TEXT_FROM.WRITE]: "once the open finishes, Apply again: the editor keeps the draft, and shows it wherever its file reads as it does now",
  [TEXT_FROM.HISTORY]: "if the open fails, try again; one that succeeds starts a new history on the version in force, so what this would have put back has to be edited in",
});

/** The packages' versions a load was made of. @param {Loaded} loaded @returns {PackageSet} */
const versionsOf = ({ packages, given, packageDiagnostics }) => ({ packages, given, packageDiagnostics });

/**
 * What a text built again lists: what loading the packages found, which comes from no text, then all that the new
 * text's build, composition and render check found. Nothing of the earlier text's stands.
 * @param {Loaded} next
 */
const diagnosticsOf = (next) => [...next.packageDiagnostics, ...next.diagnostics];

/**
 * @template {CoreRun} S
 * @param {{
 *   env: LoadEnv,
 *   current: () => Workbench<S> | null,
 *   loading: () => boolean,
 *   mount: (w: Workbench<S>, loaded: Loaded, o: { commit: () => void, from: TextFrom, starts: string }) => Array<{ code: string, severity: "error", message: string }>,
 *   adopt: (w: Workbench<S>, was: Loaded["given"], now: Loaded["given"]) => void,
 *   listed: (source: string, ds: readonly any[]) => void,
 *   problem: (message: string) => void,
 *   changed: () => void,
 * }} o  `mount` makes a new run of a load in place of the workbench's (core.js); `adopt` takes other versions of the
 *   packages as the ones in force
 */
export function createTexts(o) {
  const { env } = o;
  /** Keeps what is shown under the moment it is of, before another takes its place. @param {Workbench<S>} w */
  function leave(w) {
    if (w.editor) w.moments.set(w.at, { loaded: w.loaded, history: w.editor.snapshot() });
  }

  return {
    /**
     * The run's timeline moved to another text (a scrub, or a Resume that played an edit again): the text, its history
     * and its load are that moment's, as the run's records already are.
     * @param {Workbench<S>} w @param {Loaded} at  the load the run was handed for that text
     */
    follow(w, at) {
      if (!w.editor || at === w.at) return;
      const moment = w.moments.get(at);
      if (!moment) { o.problem("the run moved to a text the page does not hold, so the text shown is not the run's"); return; }
      leave(w);
      w.at = at;
      w.loaded = moment.loaded;
      w.editor.restore(moment.history);
      w.installs += 1;
      o.changed();
    },

    /**
     * The editor of a workbench's Program, or null when it has no text. `write` is what a release of the run asks.
     * @param {Workbench<S>} w @returns {ReturnType<typeof createEditor> | null}
     */
    editorOf(w) {
      const loaded = w.loaded;
      if (!loaded.program || !loaded.source) return null;
      return createEditor({
        text: loaded.source,
        held: versionsOf(loaded),
        // a package's modules are those of the version in force
        textFile: textFileOf({ get packages() { return w.loaded.packages; }, program: loaded.program, sourceName: loaded.sourceName, textUrls: loaded.textUrls }),
        recordOf: (/** @type {Commit["part"]} */ part) => w.run?.recordOf(part) ?? {},
        inForce: () => w.run?.textInForce() ?? true,
        rebuild: rebuildWith({
          reload: (text, held) => reloadText({ ...w.loaded, ...held }, text, env),
          restarts: (next) => (next.given === w.loaded.given ? null : `package ${changedFiles(w.loaded.given, next.given).join(", ")} changed, and new package code takes a new run`),
          current: () => (o.current() === w ? { session: w.run } : null),
          // the run cannot take the text, so it runs as a new run; the text and its history stay
          remount: (next, why, commit, from) => {
            const ran = !!w.run;
            const was = w.loaded.given;
            const versions = next.given !== was;
            // the open in flight has taken the versions it was asked with, so these would be in force here and not in it
            if (versions && o.loading()) return [{ code: "H012", severity: /** @type {const} */ ("error"), message: "another workbench is being opened, so the packages stay as they are and nothing of the change is kept", fix: LOADING_FIX[from], blames: BLAMES.MOMENT }];
            const taken = () => { commit(); if (versions) o.adopt(w, was, next.given); };
            const refused = o.mount(w, { ...next, diagnostics: diagnosticsOf(next) }, { commit: taken, from, starts: "starting the new run" });
            // a text that cannot run starts none: its own diagnostics say why
            if (!refused.length && (ran || runnable(next))) {
              const on = versions ? "that version" : "the edited text";
              const runs = runnable(next) ? `the page started a new run on ${on}` : `the page runs nothing of ${on}`;
              const restarted = ran ? ", so the timeline restarted: the moments before this edit cannot be scrubbed back to" : "";
              o.listed("editor", [{ code: "LOAD", severity: "warning", message: `${why}: ${runs}${restarted}` }]);
            }
            return refused;
          },
          // the load of the text in force, so the list's lines and records are the new text's
          installed: (next) => {
            leave(w);
            w.at = next;
            w.loaded = { ...next, diagnostics: diagnosticsOf(next) };
            w.installs += 1;
          },
        }),
      });
    },
  };
}
