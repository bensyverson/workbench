// The workbench page's wiring: the URL query, the pickers, a Core (kit/core) and the DOM that draws it: its layout of
// views and its panels. Thin: every decision is the kit's (kit/core, kit/package, kit/define, kit/workbench, kit/run,
// kit/page) or in the modules beside this one. What a workbench keeps is the Core's; what is kept here is only the DOM's
// and the devices' side of the run on the page.

import { h, fill, refill, setText } from "./dom.js";
import { createCore } from "../../core/core.js";
import { elementModuleUrl, packagesWithTests } from "../../core/load.js";
import { createSession } from "./session.js";
import { renderDiagnostics } from "./view-check.js";
import { createEditorPanel } from "./editor-panel.js";
import { createInputDevices } from "./input-devices.js";
import { dataFileOf } from "./pick-data.js";
import { parseQuery, importedPackages, fetchPackage, fetchGlue, groupUpload, packageFromBundle, contentOf, glueOf } from "../../core/sources.js";
import { drawDiagnostics } from "./diagnostics-panel.js";
import { componentView, chart, controlForm, testRow } from "./views.js";
import { createViewStage } from "./view-stage.js";
import { createToolViews } from "./tool-views.js";
import { placeLayout, showNothing, fillParams, fillControls, keysText } from "./run-panels.js";
import { statusText } from "./status-time.js";
import { traceRows } from "./trace-pane.js";
import { forRun, runsDefault } from "./key-route.js";
import { mountAsk } from "./ask-panel.js";
import { createActionPanel, fileSaver } from "./action-panel.js";
import { createHostDock, askView } from "./host-dock.js";

const $ = (/** @type {string} */ id) => /** @type {any} */ (document.getElementById(id));
const PANEL_MS = 100;

/** @typedef {ReturnType<typeof createSession>} Session */
/** @typedef {import("../../core/load.js").Loaded} Loaded */

/**
 * @param {{ importModule: (url: string) => Promise<any>, search?: string, claude?: unknown }} host  `import(url)`, which
 *   the kit's modules may not hold; the query naming what to open, for a page whose own URL cannot carry one; and an
 *   artifact's `window.claude`, which brings the request panel (ask-panel.js) where it gives `sample`
 */
export function start({ importModule, search = location.search, claude }) {
  // A package's manifest and its modules must come fresh together: a browser that keeps an old manifest and an old
  // module from before a rehash makes a matching old pair, so a fix (a rehashed runtime, say) looks stale until a
  // hard reload. The host is a development page, so every package and workbench file fetch bypasses the cache (Ben, 2026-11-28).
  const fresh = (/** @type {string} */ url) => fetch(url, { cache: "no-store" });
  /** @type {import("../../core/load.js").LoadEnv} */
  const env = {
    urls: { define: new URL("../../define/index.js", import.meta.url).href, workbench: new URL("../../workbench/index.js", import.meta.url).href },
    makeUrl: (text) => URL.createObjectURL(new Blob([text], { type: "text/javascript" })),
    importUrl: importModule,
    renderCheck: renderDiagnostics,
  };
  /** The run's views and devices on the page. @type {ReturnType<typeof createViewStage> | null} */
  let views = null;
  /** The placed tools' views, which are no run's: the diagnostics tell them. @type {ReturnType<typeof createToolViews> | null} */
  let tools = null;
  /** @type {ReturnType<typeof createInputDevices> | null} */
  let devices = null;
  const core = createCore({
    env, createSession,
    // the views are set their snapshots as each display frame ends: at most once a frame
    requestFrame: (cb) => requestAnimationFrame((ms) => { cb(ms); views?.frame(); }),
  });
  /** What the page is drawn for: which workbench, which run, and why none, and the package versions the Tests row is of. */
  const drawn = { opened: 0, run: /** @type {Session | null} */ (null), status: "", given: /** @type {Loaded["given"] | null} */ (null) };
  let lastPanels = 0;

  // the page's views are tiles a person arranges (dock.js); each view's element is index.html's and is in the document
  // wherever the dock puts it, so what is looked up by id below does not depend on the arrangement
  const dock = createHostDock({ $, name: () => core.loaded?.composed?.name ?? null });
  const actions = createActionPanel({ box: $("actions-box"), list: $("actions"), core, importModule, claude, partBox: (part) => document.querySelector(`[data-actions="${part}"]`) });
  const editorPanel = createEditorPanel({ box: () => $("code"), core, save: fileSaver(claude) });
  const diagnostics = () => { drawDiagnostics($, core.diagnostics()); dock.refresh(); };
  /** An input the run refused (a param edit outside its declaration: N008), listed with the others; the editors go back to the run's values. @param {Array<{ code: string, message: string }>} ds */
  const refused = (ds) => { if (!ds.length) return; core.refused(ds); if (core.run) refreshParams(core.run); };
  addEventListener("error", (e) => core.problem(`${e.message} (${e.filename}:${e.lineno})`));
  addEventListener("unhandledrejection", (e) => core.problem(`unhandled: ${e.reason instanceof Error ? e.reason.message : e.reason}`));

  core.subscribe((change) => {
    if (change === "diagnostics") { diagnostics(); tools?.update(); }
    else if (change === "status") redraw();
    else if (change === "selection") editorPanel.reveal(core.selection);
    else if (change === "text") {
      editorPanel.show();
      // an edited package's tests have not run
      if (core.loaded && core.loaded.given !== drawn.given) fillTests(core.loaded);
      // what a run draws once, from its declarations, again: a text put in force in place may have changed them
      if (core.run && core.run === drawn.run) { refreshParams(core.run); buildControls(core.run); }
    } else if (change === "frame") onFrame();
  });

  /** Another workbench, another run, or none: the page is drawn again for it. */
  function redraw() {
    const { status } = core;
    if (status === "loading") { $("status").textContent = "loading…"; return; }
    const loaded = core.loaded;
    if (!loaded) return;
    const another = core.opened !== drawn.opened;
    if (!another && core.run === drawn.run && status === drawn.status) return;
    devices?.stop();
    devices = null;
    views?.destroy();
    views = null;
    tools = null;
    Object.assign(drawn, { opened: core.opened, run: core.run, status });
    if (another) {
      $("code-name").textContent = loaded.sourceName || "no workbench file";
      dock.refresh();
      editorPanel.build();
      fillPresets(loaded);
      fillTests(loaded);
      // an empty list differs from none, so no notice draws it
      diagnostics();
    }
    actions.update();
    if (core.run) mount(loaded, core.run);
    else idle(status === "unrunnable" ? "built, not run: see the diagnostics" : "did not build: see the diagnostics");
  }

  // ---- loading ----
  /** The workbench file on the packages given, or the packages alone. */
  const loadSources = () => core.open();

  /** @param {Loaded} loaded */
  function fillPresets(loaded) {
    const box = $("presets");
    const items = loaded.packages.flatMap((p) => (p.loaded.examples ?? []).map((/** @type {string} */ ex) => ({ pkg: p.name, ex })));
    fill(box, items.length ? items.map(({ pkg, ex }) => h("button", { class: "btn sm", title: `load ${pkg}/${ex} alone`, onclick: () => core.openPreset(pkg, ex) }, `${pkg}/${ex.replace(/^examples\//, "")}`)) : h("span", { class: "dim" }, "none: load a package"));
  }

  /** The Tests row under Presets: a Run button (in slices, with progress and Cancel), then each test, pass or fail, with Open on a failed one. A package with no tests has no row (tests are optional). @param {Loaded} loaded */
  function fillTests(loaded) {
    drawn.given = loaded.given;
    const box = $("tests");
    box.hidden = packagesWithTests(loaded).length === 0;
    if (box.hidden) return;
    const draw = () => refill(box, testRow(core.tests, { run: () => core.runTests(draw), cancel: () => core.cancelTests(), open: (pkg, r, at) => core.openTest(pkg, r, at) }));
    draw();
  }

  /** Nothing runs: nothing of an earlier run stays, and why. @param {string} why */
  const idle = (why) => showNothing($, why, diagnostics);

  // ---- the running page ----
  /** @param {Loaded} loaded @param {Session} session  the run to draw */
  function mount(loaded, session) {
    buildParts(loaded, session);
    actions.update();
    buildControls(session);
    mountViews(loaded, session);
    // a run that is not playing (a failed test's, paused) asks for no frame that would set the views
    views?.mark();
    // gamepad and MIDI Controls (forms-74's input-devices.js): they listen once the page is unlocked
    const input = createInputDevices({ forms: () => session.forms(), control: (n, r, e) => session.control(n, r, e), navigator, requestFrame: (cb) => requestAnimationFrame(cb), report: (d) => refused([d]), locked: () => session.page.locked });
    devices = input;
    input.start();
    if (session.page.locked) session.page.onUnlock(() => { input.listen(); }); else input.listen();
    panels(core.frame ?? session.snapshot());
  }

  /** The run's frame: the views are marked, and the panels drawn at most every PANEL_MS while it plays. */
  function onFrame() {
    if (!core.run || core.run !== drawn.run) return;
    views?.mark();
    const snap = core.frame, now = performance.now();
    if (now - lastPanels >= PANEL_MS || snap.status.paused) { lastPanels = now; panels(snap); }
  }

  /** The host's own element for a generated view a layout places: the ones that are one element on this page. */
  const GENERATED = /** @type {Record<string, string>} */ ({ controls: "controls", diagnostics: "diag", editor: "code" });
  /**
   * The layout of views (the composed record's `layout`), when the composition has one: each placed view's custom
   * element in tabs, splits and stacks (view-stage.js), in place of the part's text.
   * @param {Loaded} loaded @param {Session} session
   */
  function mountViews(loaded, session) {
    const layout = session.layout;
    placeLayout($, layout);
    if (!layout) return;
    const pkgOf = (/** @type {string} */ part) => { const dialect = loaded.composed.parts.find((/** @type {any} */ q) => q.name === part)?.dialect; return loaded.packages.find((q) => q.name === dialect); };
    const toolPackage = (/** @type {string} */ name) => loaded.packages.find((q) => q.name === name && q.loaded.tool);
    /** A package's module as a URL the page can import, as a view's leaf names it. @param {Loaded["packages"][number] | undefined} pkg @param {string} module */
    const urlOf = (pkg, module) => {
      const { url, diagnostics } = pkg ? elementModuleUrl(pkg, module) : { url: null, diagnostics: [] };
      return { url, ...(url ? {} : { why: diagnostics.length ? `has a module the package does not hold: ${diagnostics.map((d) => `${d.code} ${d.message}`).join("; ")}` : `has no module ${module} in its package` }) };
    };
    const mine = createToolViews({
      facts: (reads) => core.facts(reads), act: core.act, importModule,
      listed: (ds) => core.listedOnce("tool", ds),
      toolOf: (leaf) => toolPackage(leaf.tool)?.loaded.tool ?? null,
      moduleUrl: (leaf) => urlOf(toolPackage(leaf.tool), leaf.panel),
      frame: (fn) => requestAnimationFrame(fn),
      live: () => tools === mine,
    });
    tools = mine;
    views = createViewStage({
      box: $("views"), layout, session, importModule, tool: mine.place,
      live: () => core.run === session,
      listed: (ds) => core.listed("view", ds),
      moduleUrl: (leaf) => urlOf(pkgOf(leaf.part), leaf.module),
      generated: (name) => {
        if (name === "text") return h("pre", { class: "textview", id: "views-text" });
        return Object.hasOwn(GENERATED, name) ? $(GENERATED[name]) : null;
      },
    });
  }

  /** The per-part panels, built once: inputs and param editors keep their focus while the tiles refresh. @param {Loaded} loaded @param {Session} session */
  function buildParts(loaded, session) {
    const snap = session.snapshot();
    fill($("parts"), snap.parts.map((/** @type {any} */ p) => {
      const dialect = loaded.composed.parts.find((/** @type {any} */ q) => q.name === p.part)?.dialect;
      const params = h("div", { "data-params": p.part });
      const section = h("section", { class: "part", id: `part-${p.part}` },
        h("h3", null, p.part, h("span", { class: "tag" }, dialect)),
        h("div", { class: "tiles", "data-tiles": p.part }),
        h("div", { class: "actions", "data-actions": p.part, hidden: true }),
        h("details", { open: true }, h("summary", null, "Params"), params),
        h("details", null, h("summary", null, "Traces"), h("div", { "data-traces": p.part })),
        h("details", null, h("summary", null, "State"), h("pre", { class: "state", "data-state": p.part })));
      fillPartParams(params, session, p);
      return section;
    }));
  }

  /** @param {any} box @param {Session} session @param {any} p  the part's snapshot */
  function fillPartParams(box, session, p) {
    fillParams(box, session, p, (name, v) => refused(session.setParam(p.part, name, v)));
  }
  /** After a rewind or an edited text the run's params may differ from what the editors show: build them again. @param {Session} session */
  function refreshParams(session) {
    for (const p of session.snapshot().parts) {
      const box = document.querySelector(`[data-params="${p.part}"]`);
      if (box) fillPartParams(box, session, p);
    }
  }

  /** The generated controls view: an on-screen form per wired Control, in declaration order. @param {Session} session */
  function buildControls(session) {
    const data = core.loaded ? dataFileOf(core.loaded) : () => null;
    const drew = fillControls($("controls"), session, (f) => controlForm(f, (record, phase) => refused(session.control(f.name, record, phase ? { phase } : {})), (on) => session.page.focus(on ? f.name : null), data));
    if (!drew) return;
    $("keys").textContent = keysText(session.forms());
    showLock(session);
  }
  /** The lock overlay, shown while the page waits for its one gesture. @param {Session} session */
  function showLock(session) { $("lock").hidden = !session.page.locked; }

  /** @param {import("./session.js").Snapshot} snap */
  function panels(snap) {
    const session = drawn.run, loaded = core.loaded;
    if (!session || !loaded) return;
    const { status } = snap;
    setText($("status"), statusText(status, snap.waiting));
    const scrub = $("scrub");
    scrub.max = String(snap.head);
    if (document.activeElement !== scrub) scrub.value = String(status.seconds);
    setText($("pause"), status.paused ? "Resume" : "Pause");
    const io = {
      series: (/** @type {string} */ k) => session.series.view(k),
      sweep: (/** @type {any} */ x) => session.sweepState(x.part, x.spec) ?? null,
      // the session notifies as the sweep goes, so the panels show its progress; a throw is one reported problem
      runSweep: (/** @type {any} */ x) => { session.sweep(x.part, x.spec).catch((e) => core.problem(`the sweep threw: ${e instanceof Error ? e.message : e}`)); },
      cancelSweep: (/** @type {any} */ x) => session.cancelSweep(x.part, x.spec),
      element: () => null,
    };
    for (const p of snap.parts) {
      const tiles = document.querySelector(`[data-tiles="${p.part}"]`);
      if (tiles) refill(tiles, p.tiles.map((t) => h("div", { class: "tile" }, h("h4", null, t.title), t.body.map((x) => componentView(withPart(x, p.part), io)))));
      const tr = document.querySelector(`[data-traces="${p.part}"]`);
      if (tr) fillTraces(tr, p, session);
      const st = document.querySelector(`[data-state="${p.part}"]`);
      if (st && st.parentElement?.hasAttribute("open")) st.textContent = JSON.stringify(p.state, null, 1);
    }
    shownPart(loaded, snap);
    // the generated text view, when a layout places it: each part's text, under its name when there are several
    const texts = document.getElementById("views-text");
    if (texts) texts.textContent = snap.parts.map((p) => (snap.parts.length > 1 ? `${p.part}\n` : "") + session.partText(p.part)).join("\n\n");
    // the log grows with every rebuild (a drag logs one a frame): it scrolls in its own box, and follows its newest
    // entry unless a person has scrolled back to read an older one
    const why = $("why"), text = session.why();
    if (why.textContent !== text) {
      const follow = why.scrollHeight - why.scrollTop - why.clientHeight < 8;
      why.textContent = text;
      if (follow) why.scrollTop = why.scrollHeight;
    }
  }

  /** A part's trace charts, drawn only while the Traces pane is open (the session keeps the history either way). @param {any} box @param {any} p  the part's snapshot @param {Session} session */
  function fillTraces(box, p, session) {
    const rows = traceRows(!!box.parentElement?.hasAttribute("open"), p.part, p.traces, (k) => session.series.view(k));
    if (rows) fill(box, rows.map((r) => h("div", { class: "trace" }, h("span", { class: "k" }, r.path, " ", h("b", null, String(Math.round(r.value * 1000) / 1000))), chart(r.pts, { h: 28 }))));
  }

  /** A runs component needs its part for the sweep. @param {any} x @param {string} part */
  function withPart(x, part) { x.part = part; return x; }

  /**
   * The shown part when the composition has no layout of views: its Dialect's text(state).
   * @param {Loaded} loaded @param {import("./session.js").Snapshot} snap
   */
  function shownPart(loaded, snap) {
    const box = $("textstage");
    // a layout of views is what the page shows in the text's place
    box.hidden = !!loaded.composed.layout;
    if (box.hidden) return;
    const name = loaded.composed.show;
    const part = snap.parts.find((p) => p.part === name);
    if (!part?.state) return;
    const dialect = loaded.composed.parts.find((/** @type {any} */ q) => q.name === name)?.dialect;
    const pkg = loaded.packages.find((q) => q.name === dialect);
    try { fill(box, h("pre", { class: "textview" }, pkg?.loaded.dialect.text(part.state))); } catch (e) { fill(box, h("pre", { class: "bad" }, `the text view threw: ${e instanceof Error ? e.message : e}`)); }
  }

  // ---- controls ----
  $("pause").onclick = () => { const s = core.run; if (!s) return; if (s.page.status().halted) { s.start(); s.resume(); } else if (s.page.driver.paused) s.resume(); else s.pause(); };
  $("step").onclick = () => { const s = core.run; if (s) { s.pause(); s.step(); } };
  $("scrub").oninput = (/** @type {any} */ e) => { const s = core.run; if (!s) return; s.scrub(Number(e.target.value)); refreshParams(s); };
  /** @param {KeyboardEvent} e */
  const onKey = (e) => {
    if (forRun(e) && core.run?.key(e) && runsDefault(e)) e.preventDefault();
  };
  addEventListener("keydown", onKey);
  addEventListener("keyup", onKey);
  // focus leaves the page: every held Control is let go, so nothing sticks down (requirement 13)
  addEventListener("blur", () => { core.run?.blur(); });
  // one gesture unlocks everything: focus, the hooks a Control needs (MIDI), and the run (requirement 13)
  $("lock").onclick = () => { const s = core.run; if (!s) return; s.page.unlock(); showLock(s); };

  // ---- uploads ----
  $("up-folder").onchange = async (/** @type {any} */ e) => {
    const files = /** @type {File[]} */ ([...e.target.files]);
    const entries = await Promise.all(files.map(async (f) => ({ path: f.webkitRelativePath || f.name, content: contentOf(f.webkitRelativePath || f.name, await f.arrayBuffer()) })));
    const g = groupUpload(entries);
    core.report(g.diagnostics);
    core.add(g);
    if (!g.glue && g.glues.length > 1) core.problem(`the folder holds several workbench files (${g.glues.join(", ")}) and none is workbench.js: pick one with Workbench file`);
    await loadSources();
  };
  $("up-bundle").onchange = async (/** @type {any} */ e) => {
    for (const f of /** @type {File[]} */ ([...e.target.files])) {
      const b = packageFromBundle(await f.text());
      if (b.files) core.add({ packages: { [b.label]: b.files } });
      else core.report(b.diagnostics);
    }
    await loadSources();
  };
  $("up-glue").onchange = async (/** @type {any} */ e) => {
    const f = /** @type {File | undefined} */ (e.target.files?.[0]);
    if (!f) return;
    const g = glueOf(f.name, new Uint8Array(await f.arrayBuffer()));
    core.report(g.diagnostics);
    if (g.glue) { core.add(g); await loadSources(); }
  };

  // ---- the request panel ----
  const guide = async () => {
    const response = await fresh(new URL("../../workbench/README.md", import.meta.url).href);
    if (!response.ok) throw new Error(`the workbench guide did not load (${response.status})`);
    return response.text();
  };
  // the view's element is made once and the dock moves it: closing the view leaves a request running
  mountAsk({ claude, parent: $("view-ask"), core, env, readme: guide }).then((panel) => { if (panel) dock.addView(askView($)); });

  // ---- the URL ----
  (async () => {
    const q = parseQuery(search);
    /** @param {string} dir */
    const addPackage = async (dir) => { const p = await fetchPackage(dir, fresh); core.report(p.diagnostics); core.add({ packages: { [p.label]: p.files } }); };
    if (q.workbench) {
      const url = new URL(q.workbench, location.href).href;
      const g = await fetchGlue(url, fresh);
      core.report(g.diagnostics);
      core.add(g);
      const dirs = q.packages.length ? q.packages.map((p) => new URL(p, location.href).href) : g.glue ? importedPackages(g.glue.text).map((n) => new URL(`${n}/`, url).href) : [];
      for (const dir of dirs) await addPackage(dir);
    } else {
      for (const d of q.packages) await addPackage(new URL(d, location.href).href);
    }
    if (q.preset) {
      const [pkg, ...rest] = q.preset.split("/");
      await core.openPreset(pkg, rest.join("/"));
    } else if (q.workbench || q.packages.length) await loadSources();
    else { $("status").textContent = "load a workbench: ?workbench=<file>&packages=<dirs>, or upload"; diagnostics(); }
  })();
}
