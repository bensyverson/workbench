// The Core (project/2026-11-30-core-design.md): what holds a workbench whether or not it runs. The sources and the
// loaded packages, the text and its history, the test results, the diagnostics and the run (the host's session) are its,
// with a named status and notices of change. No DOM, and it owns no document, so a page may hold two: the host hands it
// the loader's env, the frame source and what makes a run. What another workbench or another run replaces reaches
// nothing afterward: that guard is here, and a host needs none. What a tool is handed (`facts`) and what it may ask
// (`act`) are here too: a tool is outside workbench time, so nothing of it is logged.

import { createDiagnostics, listedDiagnostic, runDiagnostics, testDiagnostics } from "./diagnostics.js";
import { createEditor, rebuildWith } from "./editor.js";
import { loadWorkbench, loadPreset, loadPackagesOnly, reloadText, runLoadedTests, runnable } from "./load.js";
import { textFileOf } from "./text-file.js";
import { createListeners } from "./listeners.js";
import { TOOL_ACTIONS, actionProblem } from "../define/tool-contract.js";

/** @import { ListedDiagnostic, CoreStatus, CoreChange, CoreRun, RunOptions, Selection, ActingTool, Facts } from "./types.js" */
/** @import { Loaded, LoadEnv } from "./load.js" */
/** @import { Commit, Outcome } from "./editor.js" */
/** A run a failed test opens: its log and seed, and the instant to pause at. @typedef {{ inputs: any[], seed: number, at: number }} OpenedTest */
/** The package tests' last run. @typedef {{ running: boolean, progress: number, abort: AbortController | null, packages: Awaited<ReturnType<typeof runLoadedTests>> }} Tests */
/** What a workbench's editor says of its text between writes (`installs` counts texts put in force in place). @typedef {{ text: string | null, canUndo: boolean, canRedo: boolean, installs: number }} TextNow */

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
   * not `workbench` and reaches nothing.
   * @typedef {{ loaded: Loaded, editor: ReturnType<typeof createEditor> | null, text: TextNow, tests: Tests, run: S | null, frame: any }} Workbench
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
  let told = { status: ["empty", 0, null], text: [0, null, false, false, 0] };
  /**
   * Compares what the Core holds with what it last told, and tells what differs. Called after each of its own calls and
   * each frame of the run.
   * @param {any} [shown]  the frame's status, in place of reading the run's
   */
  function changed(shown) {
    const { halted, page, run } = runDiagnostics(shown ?? workbench?.run?.page.status());
    list.replace("tests", testDiagnostics(workbench?.tests.packages ?? []));
    list.replace("load", workbench?.loaded.diagnostics ?? []);
    list.replace("halted", halted);
    list.replace("page", page);
    list.replace("run", run);
    const t = workbench?.text;
    const now = { status: [status(), opened, workbench?.run ?? null], text: [opened, t?.text ?? null, t?.canUndo ?? false, t?.canRedo ?? false, t?.installs ?? 0] };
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

  // ---- tools ----
  /** What reads each fact: every name in TOOL_FACTS has one. @type {Record<string, () => unknown>} */
  const FACTS = { diagnostics: () => list.list() };
  /** A value copied and frozen all the way down. @param {any} v @returns {any} */
  const handed = (v) => (v !== null && typeof v === "object" ? Object.freeze(Array.isArray(v) ? v.map(handed) : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, handed(x)]))) : v);

  /**
   * Why a tool's reveal cannot be done, or null: the editor holds the workbench file (or the preset's example) and no other.
   * @param {{ file: string, line: number }} at @returns {{ message: string, fix: string } | null}
   */
  function unshowable({ file, line }) {
    const loaded = workbench?.loaded;
    if (!loaded?.sourceName) return { message: "there is no text to show a line of", fix: "open a workbench" };
    if (file !== loaded.sourceName) return { message: `the editor holds ${loaded.sourceName}, not ${file}, so line ${line} of it cannot be shown`, fix: `open ${file} in your own editor` };
    const lines = (workbench?.text.text ?? loaded.source).split("\n").length;
    return line > lines ? { message: `${file} has ${lines} lines, so line ${line} cannot be shown: the diagnostic is of an earlier text`, fix: "reveal a diagnostic of the text in force" } : null;
  }

  /**
   * One action a tool's view asked for. A refusal is listed under `tool`, once.
   * @param {ActingTool} tool @param {string} action @param {unknown} data @returns {boolean} whether it was done
   */
  function act(tool, action, data) {
    const who = `${tool.name}.view.${tool.view}`;
    const refuse = (/** @type {"H018" | "H019"} */ code, /** @type {string} */ message, /** @type {string} */ fix) => {
      listedOnce("tool", [{ code, severity: "error", message: `${who}: ${message}`, fix }]);
      return false;
    };
    if (!Object.hasOwn(TOOL_ACTIONS, action)) return refuse("H018", `"${action}" is no action`, `use one of: ${Object.keys(TOOL_ACTIONS).join(", ")}`);
    if (!tool.acts.includes(action)) return refuse("H018", `it asked to ${action}, which the tool's acts does not name`, `declare it: acts: ["${action}"]`);
    const problem = actionProblem(action, data);
    if (problem) return refuse("H018", `${action} ${problem}`, TOOL_ACTIONS[action].fix);
    // reveal is the only action there is
    const at = /** @type {{ file: string, line: number }} */ (data);
    const no = unshowable(at);
    if (no) return refuse("H019", no.message, no.fix);
    selection = Object.freeze({ file: at.file, line: at.line });
    emit("selection");
    return true;
  }

  /** Refusals as `source` lists them, each keeping its own severity. @param {string} source @param {readonly any[]} ds */
  const listed = (source, ds) => report(ds.map((d) => listedDiagnostic(source, d)));
  /** @param {string} message */
  const problem = (message) => report([listedDiagnostic("host", { code: "LOAD", severity: "error", message })]);

  // ---- the run ----
  /**
   * A new run of `loaded` in place of the workbench's, or none when a part has no runtime. The run is made first: when
   * that throws, the workbench keeps its load and its run.
   * @param {Workbench} w @param {Loaded} loaded  one that built @param {OpenedTest} [test]
   */
  function mount(w, loaded, test) {
    // the run's first frame is told once it is started and the status is, not from inside the call that starts it
    let starting = true;
    /** @type {S | null} */
    const session = runnable(loaded) ? sessionOf(w, loaded, () => starting, test) : null;
    w.run?.stop();
    w.loaded = loaded;
    w.run = session;
    w.frame = null;
    if (!session) return;
    // Open on a failed test: paused at the instant the expectation read, not running on. A run that throws here is
    // the one in front all the same, so it is heard
    try { if (test) session.seek(test.at); else session.start(); } finally { starting = false; }
  }

  /** @param {Workbench} w @param {Loaded} loaded @param {() => boolean} starting @param {OpenedTest} [test] @returns {S} */
  function sessionOf(w, loaded, starting, test) {
    /** Whether the run is the one in front: an earlier load's, or one replaced, reaches nothing. */
    const live = () => workbench === w && w.run === session;
    const session = o.createSession(loaded, {
      requestFrame: o.requestFrame,
      // a release (a Grip, a Control with `to`, a view's commit) is written back into the text: one undo step
      onCommit: (commit) => { if (live()) write(commit); },
      onFrame: (snapshot) => {
        if (!live() || starting()) return;
        w.frame = snapshot;
        changed(snapshot.status);
        emit("frame");
      },
      onProblem: (message) => { if (live()) problem(message); },
      onStage: (ds) => { if (live()) listed("stage", ds); },
      ...(test ? { run: { inputs: test.inputs, seed: test.seed } } : {}),
    });
    return session;
  }

  // ---- the text ----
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
      textFile: textFileOf(loaded),
      recordOf: (part) => w.run?.recordOf(part) ?? {},
      inForce: () => w.run?.textInForce() ?? true,
      rebuild: rebuildWith({
        reload: (text) => reloadText(w.loaded, text, env),
        current: () => ({ session: workbench === w ? w.run : null }),
        // the run cannot take the text, so it runs as a new run; the text and its history stay
        remount: (next, why) => {
          if (workbench !== w) return;
          const edited = { ...next, diagnostics: diagnosticsOf(next) };
          try { mount(w, edited); } catch (e) {
            // no run was made, so nothing moved: the text is refused
            if (w.loaded !== edited) throw e;
            // the new run is in front, so its text is the one in force
            problem(`starting the new run threw: ${thrown(e)}`);
          }
          // a text that cannot run starts none: its own diagnostics say why
          if (runnable(next)) listed("editor", [{ code: "LOAD", severity: "warning", message: `${why}: the page started a new run on the edited text` }]);
          changed();
        },
        // the list describes the text in force: its lines and its records are the new text's
        installed: (next) => {
          if (workbench !== w) return;
          w.loaded = { ...w.loaded, diagnostics: diagnosticsOf(next) };
          w.text = { ...w.text, installs: w.text.installs + 1 };
        },
      }),
    });
  }

  /**
   * One write of the text: its refusal is listed, and the text it leaves is told once it is done (an undo moves the
   * history before its text is built, so the editor is not read while it works).
   * @param {(editor: ReturnType<typeof createEditor>) => Promise<Outcome>} job @returns {Promise<Outcome>}
   */
  async function edit(job) {
    const w = workbench;
    if (!w?.editor) return { ok: false, diagnostics: [{ code: "LOAD", severity: "error", message: "there is no text to edit" }] };
    const r = await job(w.editor);
    if (workbench !== w) return r;
    w.text = { text: w.editor.text, canUndo: w.editor.canUndo, canRedo: w.editor.canRedo, installs: w.text.installs };
    // a stale draft is its writer's to make again: nothing is wrong with the workbench
    if (!r.ok && !r.stale) listed("editor", r.diagnostics);
    changed();
    return r;
  }
  /** A release's value written back into the text. @param {Commit} commit */
  const write = (commit) => edit((editor) => editor.write(commit));

  // ---- opening ----
  /**
   * Opens what `make` loads in place of the workbench before it, whose run stops as the load starts. A load that
   * throws is a reported problem and leaves that workbench, its run stopped. So is a run that cannot be made of what
   * loaded, which is then opened with no run, or that throws as it starts.
   * @param {() => Promise<Loaded>} make @param {OpenedTest} [test]  for this load's run only, which keeps the test results
   */
  async function open(make, test) {
    const mine = ++asked;
    workbench?.run?.stop();
    loading = true;
    changed();
    /** @type {Loaded | null} */
    let loaded = null;
    let why = "";
    try { loaded = await make(); } catch (e) { why = thrown(e); }
    if (mine !== asked) return;
    loading = false;
    if (!loaded) { problem(`loading threw: ${why}`); return; }
    const before = workbench;
    before?.run?.stop();
    if (!test) before?.tests.abort?.abort();
    /** @type {Workbench} */
    const w = { loaded, editor: null, text: { text: null, canUndo: false, canRedo: false, installs: 0 }, tests: (test && before?.tests) || noTests(), run: null, frame: null };
    w.editor = editorOf(w);
    w.text = { ...w.text, text: w.editor?.text ?? null };
    workbench = w;
    opened += 1;
    try { if (loaded.composed) mount(w, loaded, test); } catch (e) {
      problem(`${w.run ? "starting the run threw" : "no run could be made, so the workbench does not run"}: ${thrown(e)}`);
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
    get text() { return workbench?.text.text ?? null; },
    get canUndo() { return workbench?.text.canUndo ?? false; },
    get canRedo() { return workbench?.text.canRedo ?? false; },
    /** Whether a history step (an Outcome's `step`) can still be reached by undo or redo, or is in force. @param {number} step */
    hasStep: (step) => workbench?.editor?.has(step) ?? false,
    /** The line a tool asked to have shown, or null. */
    get selection() { return selection; },
    /**
     * What a tool that reads these facts is handed: plain frozen copies, by name.
     * @param {readonly string[]} reads @returns {Facts}
     */
    facts: (reads) => Object.freeze(Object.fromEntries(reads.map((name) => [name, handed(FACTS[name]())]))),
    act,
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
