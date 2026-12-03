// The Core (project/2026-11-30-core-design.md): what holds a workbench whether or not it runs. The sources and the
// loaded packages, the text and its history, the test results, the diagnostics and the run (the host's session) are its,
// with a named status and notices of change. No DOM, and it owns no document, so a page may hold two: the host hands it
// the loader's env, the frame source and what makes a run. What another workbench or another run replaces reaches
// nothing afterward: that guard is here, and a host needs none. What a tool is handed (`facts`) and what it may ask
// (`act`) are here too: a tool is outside workbench time, so nothing of it is logged.

import { createDiagnostics, listedDiagnostic, runDiagnostics, testDiagnostics } from "./diagnostics.js";
import { createEditor, rebuildWith, BLAMES, STALE_CAUSE, TEXT_FROM } from "./editor.js";
import { loadWorkbench, loadPreset, loadPackagesOnly, reloadText, runLoadedTests, runnable } from "./load.js";
import { textFileOf } from "./text-file.js";
import { createListeners } from "./listeners.js";
import { createToolActs } from "./tool-acts.js";
import { packageFiles, readPackageFile, editPackage, lockOf, changedFiles, packageBundle } from "./package-files.js";

/** @import { ListedDiagnostic, CoreStatus, CoreChange, CoreRun, RunOptions, Selection } from "./types.js" */
/** @import { Loaded, LoadEnv } from "./load.js" */
/** @import { Commit, Outcome, TextFrom, EditorDiagnostic } from "./editor.js" */
/** @import { PackageSet } from "./package-files.js" */
/** A run a failed test opens: its log and seed, and the instant to pause at. @typedef {{ inputs: any[], seed: number, at: number }} OpenedTest */
/** The package tests' last run. @typedef {{ running: boolean, progress: number, abort: AbortController | null, packages: Awaited<ReturnType<typeof runLoadedTests>> }} Tests */

/** @returns {Tests} */
const noTests = () => ({ running: false, progress: 0, abort: null, packages: [] });
/** @param {unknown} e */
const thrown = (e) => (e instanceof Error ? e.stack ?? e.message : String(e));
/** Whether two keys differ, part by part, by identity. @param {unknown[]} a @param {unknown[]} b */
const differ = (a, b) => a.some((x, i) => x !== b[i]);

/**
 * @template {CoreRun} S
 * @param {{
 *   env: LoadEnv,
 *   requestFrame: (callback: (ms: number) => void) => unknown,
 *   createSession: (loaded: Loaded, options: RunOptions) => S,
 * }} o  `createSession` makes a run of a load that can be run (kit/page/host's session)
 */
export function createCore(o) {
  const { env } = o;
  /**
   * A workbench opened: everything that lives until another is. What an earlier one is still doing finds that it is
   * not `workbench` and reaches nothing. What is in force is held once: the text and its steps by `editor`, whose
   * history moves only as a text is put in force, with `loaded` (that text's load) and `run` assigned at that same
   * point. `installs` counts the texts put in force in place, and those the run's timeline moved to.
   * The run's timeline holds the text (a text put in force in place is an entry of its log), so each text it can be
   * scrubbed to is a moment: `at` names the one shown, by the load the run was handed, and `moments` keeps, for each
   * one left, the load and the history to show again. A new run is a new timeline.
   * @typedef {{ loaded: Loaded, editor: ReturnType<typeof createEditor> | null, installs: number, tests: Tests, run: S | null, frame: any, at: Loaded, moments: Map<Loaded, { loaded: Loaded, history: ReturnType<ReturnType<typeof createEditor>["snapshot"]> }> }} Workbench
   */
  /** @type {Workbench | null} */
  let workbench = null;
  /** What has been given to open, kept over uploads. @type {{ packages: Record<string, Record<string, string | Uint8Array>>, glue: { path: string, text: string } | null }} */
  const sources = { packages: {}, glue: null };
  /** The line a tool asked to have shown, until the text moves. @type {Selection | null} */
  let selection = null;
  const list = createDiagnostics();
  /** Whether a listener's throw is being told: one that throws on hearing of it is appended, and told no further. */
  let listingThrow = false;
  const listeners = createListeners((change, e) => {
    const d = listedDiagnostic("host", { code: "LOAD", severity: "error", message: `a listener of the workbench threw when told "${change}" changed: ${e instanceof Error ? e.message : e}` });
    if (list.list().some((x) => x.text === d.text)) return;
    list.report([d]);
    // a throw that reads differently each time would otherwise go round for ever
    if (listingThrow) return;
    listingThrow = true;
    try { changed(); } finally { listingThrow = false; }
  });
  const emit = listeners.tell;
  // the list's first notice tells even an empty one: it is given here, while nobody listens
  list.notify();
  list.subscribe(() => emit("diagnostics"));
  /** How many workbenches have been opened, and the latest asked for: of two loads in flight, the last asked wins. */
  let opened = 0;
  let asked = 0;
  let loading = false;

  /** @returns {CoreStatus} */
  const status = () => {
    if (loading) return "loading";
    if (!workbench) return "empty";
    if (workbench.run) return "running";
    return workbench.loaded.composed ? "unrunnable" : "unbuilt";
  };

  /** What was last told, to compare with. @type {{ status: unknown[], text: unknown[] }} */
  let told = { status: ["empty", 0, null], text: [0, null, false, false, 0, null] };
  /** Lists under `host` what is not there yet, telling nobody: for what fails while the Core is telling. @param {string} message */
  function noted(message) {
    const d = listedDiagnostic("host", { code: "LOAD", severity: "error", message });
    if (!list.list().some((x) => x.text === d.text)) list.report([d]);
  }

  /**
   * Compares what the Core holds with what it last told, and tells what differs. Called after each of its own calls and
   * each frame of the run. It does not throw: it follows changes already made.
   * @param {any} [shown]  the frame's status, in place of reading the run's
   */
  function changed(shown) {
    list.replace("tests", testDiagnostics(workbench?.tests.packages ?? []));
    list.replace("load", workbench?.loaded.diagnostics ?? []);
    try {
      const { halted, page, run } = runDiagnostics(shown ?? workbench?.run?.page.status());
      list.replace("halted", halted);
      list.replace("page", page);
      list.replace("run", run);
    } catch (e) {
      noted(`the run's status could not be read, so what it lists is as it was last read: ${e instanceof Error ? e.message : e}`);
    }
    const editor = workbench?.editor;
    const now = { status: [status(), opened, workbench?.run ?? null], text: [opened, editor?.text ?? null, editor?.canUndo ?? false, editor?.canRedo ?? false, workbench?.installs ?? 0, workbench?.loaded.given ?? null] };
    const was = told;
    // kept before anyone is told, since a listener may call back into the Core
    told = now;
    if (differ(now.status, was.status)) emit("status");
    if (differ(now.text, was.text)) {
      emit("text");
      // its line may be another's now
      if (selection) { selection = null; emit("selection"); }
    }
    list.notify();
  }

  /** Appends to what the host and its tools have reported. @param {readonly ListedDiagnostic[]} reported */
  function report(reported) {
    if (!reported.length) return;
    list.report(reported);
    changed();
  }
  /** Reports what the list does not already say, so what a tool or a view does again and again is listed once. @param {string} source @param {readonly any[]} ds */
  function listedOnce(source, ds) {
    const said = new Set(list.list().filter((d) => d.source === source).map((d) => d.text));
    report(ds.map((d) => listedDiagnostic(source, d)).filter((d) => !said.has(d.text)));
  }

  const tools = createToolActs({
    list: list.list, listedOnce,
    loaded: () => workbench?.loaded ?? null,
    select: (at) => { selection = at; emit("selection"); },
  });

  /** Refusals as `source` lists them, each keeping its own severity. @param {string} source @param {readonly any[]} ds */
  const listed = (source, ds) => report(ds.map((d) => listedDiagnostic(source, d)));
  /** @param {string} message */
  const problem = (message) => report([listedDiagnostic("host", { code: "LOAD", severity: "error", message })]);

  // ---- the run ----
  /**
   * One step after a change has been made: it cannot undo that, so its throw is listed and no more.
   * @param {string} what @param {(() => unknown) | undefined} step
   */
  function after(what, step) {
    try { step?.(); } catch (e) { problem(`${what} threw: ${thrown(e)}`); }
  }

  /**
   * Why a new run refuses an edit, as one in place would: the parts it could not start that were not already stopped
   * so, with the same build, in the run it would replace. @param {S} session @param {S} before
   */
  function unstartable(session, before) {
    const had = new Set(before.unstarted().map((p) => `${p.part} ${p.key}`));
    return session.unstarted().filter((p) => !had.has(`${p.part} ${p.key}`))
      .map((p) => ({ code: p.code, severity: /** @type {const} */ ("error"), message: `a new run cannot start part ${p.part} by this text: ${p.message}` }));
  }

  /**
   * A new run of `loaded` in place of the workbench's, or none when a part has no runtime. The run is made first:
   * when that throws, or the run of a newly written text cannot start a part (the answer says why), the workbench
   * keeps its load and its run. A text from the history was in force before, so its run is taken with that part
   * stopped. Then the swap, with `commit`; what throws after it leaves the new run in front and is listed. Answers
   * why the run was refused, empty when it was not.
   * @param {Workbench} w @param {Loaded} loaded  one that built
   * @param {{ test?: OpenedTest, commit?: () => void, from?: TextFrom, starts?: string }} [o]  `commit` and `from`: an
   *   edit's, `commit` called at the swap
   */
  function mount(w, loaded, { test, commit, from, starts = "starting the run" } = {}) {
    // the run's first frame is told once it is started and the status is, not from inside the call that starts it
    let starting = true;
    /** @type {S | null} */
    const session = runnable(loaded) ? sessionOf(w, loaded, () => starting, test) : null;
    const before = w.run;
    if (commit && from !== TEXT_FROM.HISTORY && session && before) {
      const drop = () => after("stopping the run that was refused", () => session.stop());
      /** @type {ReturnType<typeof unstartable>} */
      let refused;
      try { refused = unstartable(session, before); } catch (e) { drop(); throw e; }
      if (refused.length) { drop(); return refused; }
    }
    // the commit point
    w.loaded = loaded;
    w.at = loaded;
    w.moments = new Map();
    w.run = session;
    w.frame = null;
    commit?.();
    after("stopping the run before", before ? () => before.stop() : undefined);
    // Open on a failed test: paused at the instant the expectation read, not running on. A run that throws here is
    // the one in front all the same, so it is heard
    after(starts, session ? () => (test ? session.seek(test.at) : session.start()) : undefined);
    starting = false;
    return [];
  }

  /** @param {Workbench} w @param {Loaded} loaded @param {() => boolean} starting @param {OpenedTest} [test] @returns {S} */
  function sessionOf(w, loaded, starting, test) {
    /** Whether the run is the one in front: an earlier load's, or one replaced, reaches nothing. */
    const live = () => workbench === w && w.run === session;
    const session = o.createSession(loaded, {
      requestFrame: o.requestFrame,
      // a release (a Grip, a Control with `to`, a view's commit) is written back into the text: one undo step
      onCommit: (commit) => (live() ? write(commit) : undefined),
      onScrub: () => { if (live()) w.editor?.abandon(); },
      onFrame: (snapshot) => {
        if (!live() || starting()) return;
        w.frame = snapshot;
        changed(snapshot.status);
        emit("frame");
      },
      onProblem: (message) => { if (live()) problem(message); },
      onStage: (ds) => { if (live()) listed("stage", ds); },
      onText: (at) => { if (live()) follow(w, at); },
      ...(test ? { run: { inputs: test.inputs, seed: test.seed } } : {}),
    });
    return session;
  }

  // ---- the text ----
  /** The packages' versions a load was made of. @param {Loaded} loaded @returns {PackageSet} */
  const versionsOf = ({ packages, given, packageDiagnostics }) => ({ packages, given, packageDiagnostics });
  /**
   * Other versions of the packages are now in force: the page opens presets and workbenches on them too, until a
   * package is given again, and the tests run before are not of them.
   * @param {Workbench} w @param {Loaded["given"]} was @param {Loaded["given"]} now
   */
  function adopt(w, was, now) {
    for (const label of Object.keys(now)) if (now[label] !== was[label] && sources.packages[label] === was[label]) sources.packages = { ...sources.packages, [label]: now[label] };
    w.tests.abort?.abort();
    w.tests = noTests();
  }
  /** Keeps what is shown under the moment it is of, before another takes its place. @param {Workbench} w */
  function leave(w) {
    if (w.editor) w.moments.set(w.at, { loaded: w.loaded, history: w.editor.snapshot() });
  }
  /**
   * The run's timeline moved to another text (a scrub, or a Resume that played an edit again): the text, its history
   * and its load are that moment's, as the run's records already are.
   * @param {Workbench} w @param {Loaded} at  the load the run was handed for that text
   */
  function follow(w, at) {
    if (!w.editor || at === w.at) return;
    const moment = w.moments.get(at);
    if (!moment) { problem("the run moved to a text the page does not hold, so the text shown is not the run's"); return; }
    leave(w);
    w.at = at;
    w.loaded = moment.loaded;
    w.editor.restore(moment.history);
    w.installs += 1;
    changed();
  }

  /**
   * What a text built again lists: what loading the packages found, which comes from no text, then all that the new
   * text's build, composition and render check found. Nothing of the earlier text's stands.
   * @param {Loaded} next
   */
  const diagnosticsOf = (next) => [...next.packageDiagnostics, ...next.diagnostics];
  /** @param {Workbench} w @returns {ReturnType<typeof createEditor> | null} */
  function editorOf(w) {
    const loaded = w.loaded;
    if (!loaded.program || !loaded.source) return null;
    return createEditor({
      text: loaded.source,
      held: versionsOf(loaded),
      // a package's modules are those of the version in force
      textFile: textFileOf({ get packages() { return w.loaded.packages; }, program: loaded.program, sourceName: loaded.sourceName, textUrls: loaded.textUrls }),
      recordOf: (part) => w.run?.recordOf(part) ?? {},
      inForce: () => w.run?.textInForce() ?? true,
      rebuild: rebuildWith({
        reload: (text, held) => reloadText({ ...w.loaded, ...held }, text, env),
        restarts: (next) => (next.given === w.loaded.given ? null : `package ${changedFiles(w.loaded.given, next.given).join(", ")} changed, and new package code takes a new run`),
        current: () => (workbench === w ? { session: w.run } : null),
        // the run cannot take the text, so it runs as a new run; the text and its history stay
        remount: (next, why, commit, from) => {
          const ran = !!w.run;
          const was = w.loaded.given;
          const versions = next.given !== was;
          // the open in flight has taken the versions it was asked with, so these would be in force here and not in it
          if (versions && loading) return [{ code: "H012", severity: /** @type {const} */ ("error"), message: "another workbench is being opened, so the packages stay as they are and nothing of the change is kept", fix: "try again once the open finishes", blames: BLAMES.MOMENT }];
          const taken = () => { commit(); if (versions) adopt(w, was, next.given); };
          const refused = mount(w, { ...next, diagnostics: diagnosticsOf(next) }, { commit: taken, from, starts: "starting the new run" });
          // a text that cannot run starts none: its own diagnostics say why
          if (!refused.length && (ran || runnable(next))) {
            const on = versions ? "that version" : "the edited text";
            const runs = runnable(next) ? `the page started a new run on ${on}` : `the page runs nothing of ${on}`;
            const restarted = ran ? ", so the timeline restarted: the moments before this edit cannot be scrubbed back to" : "";
            listed("editor", [{ code: "LOAD", severity: "warning", message: `${why}: ${runs}${restarted}` }]);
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
  }

  /**
   * One write of the text: its refusal is listed, and what it leaves is told once it is done.
   * @param {(editor: ReturnType<typeof createEditor>) => Promise<Outcome>} job
   * @param {string} [released]  a release's part: refused, its preview is taken out of the run too
   * @returns {Promise<Outcome>}
   */
  async function edit(job, released) {
    const w = workbench;
    if (!w?.editor) return { ok: false, diagnostics: [{ code: "LOAD", severity: "error", message: "there is no text to edit" }] };
    const r = await job(w.editor);
    if (workbench !== w) return r;
    // a stale draft is its writer's to make again: nothing is wrong with the workbench. One the timeline dropped is
    // listed all the same: the person asked for it and then moved, and nothing else says it is gone
    if (!r.ok && r.cause === STALE_CAUSE.TIMELINE) listed("editor", r.diagnostics);
    else if (!r.ok && !r.stale) {
      listed("editor", r.diagnostics);
      const run = w.run;
      if (released !== undefined) after("putting the text back in the run", run ? () => run.restore(released) : undefined);
    }
    changed();
    return r;
  }
  /** A release's value written back into the text. @param {Commit} commit */
  const write = (commit) => edit((editor) => editor.write(commit), commit.part);
  /**
   * The person's text of one package file, as a new version of the package (package-files.js's `editPackage`), put in
   * force under the Program's text as a new run: one undo step.
   * @param {string} label @param {string} path @param {string} draft
   */
  async function applyFile(label, path, draft) {
    const w = workbench;
    /** @type {EditorDiagnostic[]} */
    let warnings = [];
    const done = await edit((editor) => editor.revise(`the edit of ${label}/${path}`, async (held) => {
      const made = await editPackage(held, label, path, draft, env);
      if (!made.ok) return made;
      warnings = made.warnings;
      return { ok: true, held: made.set ?? held };
    }));
    if (done.ok && done.changed && workbench === w) listed("editor", warnings);
    return done;
  }

  // ---- opening ----
  /**
   * Opens what `make` loads in place of the workbench before it, whose run stops as the load starts. A load that
   * throws is a reported problem and leaves that workbench, its run stopped. The new one is then in front: a run that
   * cannot be made of what loaded leaves it with none, and one that throws as it starts stays, each listed.
   * @param {() => Promise<Loaded>} make @param {OpenedTest} [test]  for this load's run only, which keeps the test results
   */
  async function open(make, test) {
    const mine = ++asked;
    const running = workbench?.run;
    after("stopping the run before", running ? () => running.stop() : undefined);
    loading = true;
    changed();
    const now = () => workbench;
    /** @type {Workbench | null} */
    let w = null;
    let why = "";
    try {
      const loaded = await make();
      if (mine !== asked) return;
      /** @type {Workbench} */
      const made = { loaded, editor: null, installs: 0, tests: (test && now()?.tests) || noTests(), run: null, frame: null, at: loaded, moments: new Map() };
      made.editor = editorOf(made);
      w = made;
    } catch (e) {
      if (mine !== asked) return;
      why = thrown(e);
    }
    loading = false;
    if (!w) { problem(`loading threw: ${why}`); return; }
    const before = now();
    // a write since the load started may have given it a new run
    const since = before?.run;
    after("stopping the run before", since && since !== running ? () => since.stop() : undefined);
    if (!test) before?.tests.abort?.abort();
    workbench = w;
    opened += 1;
    try { if (w.loaded.composed) mount(w, w.loaded, { test }); } catch (e) {
      problem(`no run could be made, so the workbench does not run: ${thrown(e)}`);
    }
    changed();
  }

  /** The workbench file on the packages given, or the packages alone when there is none. */
  const openSources = () => {
    const { packages, glue } = sources;
    return open(() => (glue ? loadWorkbench({ packages, glue }, env) : loadPackagesOnly(packages, env)));
  };

  // ---- the package tests ----
  /** Runs every loaded package's tests, in slices; `progress` is called as `tests` changes. @param {() => void} [progress] */
  async function runTests(progress) {
    const w = workbench;
    if (!w) return;
    const tests = w.tests;
    tests.abort?.abort();
    const abort = new AbortController();
    Object.assign(tests, { running: true, progress: 0, abort, packages: [] });
    // an abandoned run says nothing: another run's, or another workbench's, owns the row
    const mine = () => workbench?.tests === tests && tests.abort === abort;
    const said = () => { if (mine()) { changed(); progress?.(); } };
    said();
    try {
      const packages = await runLoadedTests(w.loaded, env, { signal: abort.signal, onProgress: (f) => { if (mine()) { tests.progress = f; progress?.(); } } });
      if (mine()) Object.assign(tests, { progress: 1, packages });
    } finally {
      if (mine()) { Object.assign(tests, { running: false, abort: null }); changed(); progress?.(); }
    }
  }

  return {
    get status() { return status(); },
    /** How many workbenches have been opened: it differs when `loaded`, the text and the tests are another's. */
    get opened() { return opened; },
    /** The load in force, or null when nothing is opened. */
    get loaded() { return workbench?.loaded ?? null; },
    /** The run, or null when nothing runs. */
    get run() { return workbench?.run ?? null; },
    /** The run's last snapshot as a frame gave it, or null before its first. */
    get frame() { return workbench?.frame ?? null; },
    /** The Program's text in force, or null when there is none. */
    get text() { return workbench?.editor?.text ?? null; },
    get canUndo() { return workbench?.editor?.canUndo ?? false; },
    get canRedo() { return workbench?.editor?.canRedo ?? false; },
    /** How many times the run's timeline has moved under this workbench's writes (editor.js's `moves`). */
    get timelineMoves() { return workbench?.editor?.moves ?? 0; },
    /** Whether a history step (an Outcome's `step`) can still be reached by undo or redo, or is in force. @param {number} step */
    hasStep: (step) => workbench?.editor?.has(step) ?? false,
    /** The packages of what is loaded, each with the files its manifest lists (package-files.js). */
    packageFiles: () => (workbench ? packageFiles(workbench.loaded) : []),
    /**
     * One of those files, in the version in force, to read; a text file that cannot be edited says why (`locked`).
     * @param {string} label @param {string} path @returns {import("./types.js").FileRead}
     */
    readPackageFile: (label, path) => {
      const loaded = workbench?.loaded ?? { given: {}, packages: [] };
      const r = readPackageFile(loaded, label, path);
      const locked = r.state === "text" ? lockOf(loaded, label, path, !!workbench?.editor) : null;
      return r.state !== "text" || locked === null ? r : { ...r, locked };
    },
    /** A package as a bundle file, in the version in force, or null for a label that is not loaded. @param {string} label */
    packageBundle: (label) => (workbench ? packageBundle(workbench.loaded, label) : null),
    applyFile,
    /** The line a tool asked to have shown, or null. */
    get selection() { return selection; },
    /**
     * What a tool that reads these facts is handed: plain frozen copies, by name.
     * @param {readonly string[]} reads @returns {Facts}
     */
    facts: tools.facts,
    act: tools.act,
    listedOnce,
    /** The package tests' last run. */
    get tests() {
      const { running, progress, packages } = workbench?.tests ?? noTests();
      return { running, progress, packages };
    },

    /** Adds packages (by label) and the workbench file to what `open` opens. @param {{ packages?: Record<string, Record<string, string | Uint8Array>>, glue?: { path: string, text: string } | null }} given */
    add(given) {
      sources.packages = { ...sources.packages, ...given.packages };
      if (given.glue) sources.glue = given.glue;
    },
    open: openSources,
    /** One package's example, run alone. @param {string} pkg @param {string} example */
    openPreset: (pkg, example) => open(() => loadPreset({ packages: sources.packages, package: pkg, example }, env)),
    /**
     * A failed test's example, its page Controls unwired, with the test's log as the run's inputs, paused at `at`. The
     * test results stay.
     * @param {string} pkg @param {any} result  one of `tests.packages[].results` @param {number} at
     */
    async openTest(pkg, result, at) {
      const example = (workbench?.loaded.packages.find((p) => p.name === pkg)?.loaded.tests ?? []).find((/** @type {any} */ t) => t.name === result.name)?.example;
      if (!example) return problem(`test ${result.name}: its example is not known`);
      await open(() => loadPreset({ packages: sources.packages, package: pkg, example, wirePage: false }, env), { inputs: result.log.inputs, seed: result.log.header.seed, at });
    },
    runTests,
    cancelTests: () => { workbench?.tests.abort?.abort(); },

    /** The person's text, built and put in force: one undo step. `from` and `may`: editor.js's apply. @param {string} draft @param {string} [from] @param {() => boolean} [may] */
    apply: (draft, from, may) => edit((editor) => editor.apply(draft, from, may)),
    write,
    /** editor.js's undo. @param {number} [from] @param {() => boolean} [may] */
    undo: (from, may) => edit((editor) => editor.undo(from, may)),
    redo: () => edit((editor) => editor.redo()),

    /** The one list (diagnostics.js's slots). */
    diagnostics: () => list.list(),
    report,
    listed,
    problem,
    /** Inputs the run refused (a param edit outside its declaration), listed under `run` as errors. @param {readonly any[]} ds */
    refused: (ds) => listed("run", ds.map((d) => ({ ...d, severity: "error" }))),
    /** `listener(change)` is told what differs; returns the unsubscribe. Its throw is listed under `host`, once. @param {(change: CoreChange) => void} listener */
    subscribe: (listener) => listeners.add(listener),
  };
}
