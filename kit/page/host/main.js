// The workbench page's wiring: the URL query, the pickers, a session on a canvas, and the panels. Thin: every
// decision is the kit's (kit/package, kit/compose, kit/run, kit/page) or in the modules beside this one.

import { h, fill } from "./dom.js";
import { loadWorkbench, loadPreset, loadPackagesOnly, hostDiagnostic, elementModuleUrl, runLoadedTests, packagesWithTests, reloadText } from "./load.js";
import { createSession } from "./session.js";
import { createEditorPanel } from "./editor-panel.js";
import { wireStage } from "./stage-wiring.js";
import { createNavigator } from "./viewport.js";
import { stageBacking } from "./stage-scale.js";
import { ELEMENT_EVENTS } from "./element-events.js";
import { createInputDevices } from "./input-devices.js";
import { dataFileOf } from "./pick-data.js";
import { parseQuery, importedPackages, fetchPackage, fetchGlue, groupUpload, packageFromBundle, contentOf, glueOf } from "./sources.js";
import { diagnosticsView, componentView, paramEditor, chart, controlForm } from "./views.js";
import { createViewStage } from "./view-stage.js";
import { placedGenerated } from "./view-layout.js";
import { timeLabel } from "./status-time.js";

const $ = (/** @type {string} */ id) => /** @type {any} */ (document.getElementById(id));
const PANEL_MS = 100;

/** @typedef {{ loaded: import("./load.js").Loaded, session: ReturnType<typeof createSession> | null, elements: Map<string, any>, editor: import("./editor-panel.js").EditorHolder["editor"], devices: ReturnType<typeof createInputDevices> | null, views: ReturnType<typeof createViewStage> | null }} Current */

/**
 * @param {{ importModule: (url: string) => Promise<any> }} host  `import(url)`, which the kit's modules may not hold
 */
export function start({ importModule }) {
  // A package's manifest and its modules must come fresh together: a browser that keeps an old manifest and an old
  // module from before a rehash makes a matching old pair, so a fix (a rehashed runtime, say) looks stale until a
  // hard reload. The host is a development page, so every package and glue fetch bypasses the cache (Ben, 2026-11-28).
  const fresh = (/** @type {string} */ url) => fetch(url, { cache: "no-store" });
  /** @type {import("./load.js").LoadEnv} */
  const env = {
    urls: { define: new URL("../../define/index.js", import.meta.url).href, compose: new URL("../../compose/index.js", import.meta.url).href },
    makeUrl: (text) => URL.createObjectURL(new Blob([text], { type: "text/javascript" })),
    importUrl: importModule,
  };
  /** @type {{ packages: Record<string, Record<string, string | Uint8Array>>, glue: { path: string, text: string } | null, profile: string }} */
  const input = { packages: {}, glue: null, profile: "" };
  /** @type {Current | null} */
  let current = null;
  /** @type {import("./load.js").HostDiagnostic[]} */
  let hostProblems = [];
  let lastPanels = 0, lastDiag = "";
  /** The package tests' last run: shown as the Tests row under Presets, and as the "tests" diagnostics group. @type {{ running: boolean, progress: number, abort: AbortController | null, packages: Array<{ package: string, results: any[], diagnostics: any[] }> }} */
  let tests = { running: false, progress: 0, abort: null, packages: [] };
  /** The run a failed test opens: its log and seed, and the instant to pause at. @type {{ inputs: any[], seed: number, at: number } | null} */
  let opening = null;

  /** @param {string} message */
  const problem = (message) => { hostProblems.push(hostDiagnostic("host", { code: "LOAD", severity: "error", message })); showDiagnostics(); };
  /** An input the run refused (a param edit outside its declaration: N008), listed with the others; the editors go back to the run's values. @param {Array<{ code: string, message: string }>} ds */
  const refused = (ds) => { if (!ds.length) return; hostProblems.push(...ds.map((d) => hostDiagnostic("run", { ...d, severity: "error" }))); showDiagnostics(); if (current?.session) refreshParams(current.session); };
  /** Refusals that keep their own severity (an H011 is a warning): the editor's and a custom element's. @param {string} source @param {Array<{ code: string, message: string, severity?: string, fix?: string }>} ds */
  const listed = (source, ds) => { if (!ds.length) return; hostProblems.push(...ds.map((d) => hostDiagnostic(source, d))); showDiagnostics(); };
  /** The stage's zoom and pan (viewport.js): not logged. */
  const nav = createNavigator();
  const editorPanel = createEditorPanel({ box: () => $("code"), listed, reload: (loaded, text) => reloadText(loaded, text, env), mount: (loaded) => mount(loaded), checked: () => showDiagnostics() });
  const stage = wireStage({ $, session: () => current?.session ?? null, nav, problem, showLock: (s) => showLock(s) });
  addEventListener("error", (e) => problem(`${e.message} (${e.filename}:${e.lineno})`));
  addEventListener("unhandledrejection", (e) => problem(`unhandled: ${e.reason instanceof Error ? e.reason.message : e.reason}`));

  // ---- loading ----
  /** @param {() => Promise<import("./load.js").Loaded>} make */
  async function run(make) {
    current?.session?.stop();
    $("status").textContent = "loading…";
    let loaded;
    try { loaded = await make(); } catch (e) { loaded = null; problem(`loading threw: ${e instanceof Error ? e.stack ?? e.message : e}`); }
    if (!loaded) return;
    current?.devices?.stop();
    current?.views?.destroy();
    current = { loaded, session: null, elements: new Map(), editor: null, devices: null, views: null };
    nav.fit();
    $("code-name").textContent = loaded.sourceName || "no glue";
    editorPanel.build(current);
    fillPresets(loaded);
    if (!opening) tests = { running: false, progress: 0, abort: null, packages: [] };
    fillTests(loaded);
    if (loaded.composed) await mount(loaded);
    else { fill($("parts")); $("status").textContent = "did not build: see the diagnostics"; }
    showDiagnostics();
  }
  const loadGlue = () => input.glue
    ? run(() => loadWorkbench({ packages: input.packages, glue: input.glue ?? { path: "", text: "" }, ...(input.profile ? { profile: input.profile } : {}) }, env))
    : run(() => loadPackagesOnly(input.packages, env));

  /** @param {import("./load.js").Loaded} loaded */
  function fillPresets(loaded) {
    const box = $("presets");
    const items = loaded.packages.flatMap((p) => (p.loaded.examples ?? []).map((/** @type {string} */ ex) => ({ pkg: p.name, ex })));
    fill(box, items.length ? items.map(({ pkg, ex }) => h("button", { class: "btn sm", title: `load ${pkg}/${ex} alone`, onclick: () => run(() => loadPreset({ packages: input.packages, package: pkg, example: ex, ...(input.profile ? { profile: input.profile } : {}) }, env)) }, `${pkg}/${ex.replace(/^examples\//, "")}`)) : h("span", { class: "dim" }, "none: load a package"));
  }

  /** The Tests row under Presets: a Run button (in slices, with progress and Cancel), then each test, pass or fail, with Open on a failed one. A package with no tests has no row (tests are optional). @param {import("./load.js").Loaded} loaded */
  function fillTests(loaded) {
    const box = $("tests");
    const withTests = packagesWithTests(loaded);
    box.hidden = withTests.length === 0;
    if (!withTests.length) return;
    const draw = () => fill(box,
      h("button", { class: "btn sm", onclick: tests.running ? () => tests.abort?.abort() : () => runTestsRow(loaded) }, tests.running ? `Cancel (${Math.round(tests.progress * 100)}%)` : "Run tests"),
      ...tests.packages.flatMap((p) => p.results.map((/** @type {any} */ r) => {
        const failed = r.diagnostics.find((/** @type {any} */ d) => d.at !== undefined) ?? r.diagnostics[0];
        return h("span", { class: "testresult" },
          h("span", { class: r.ok ? "tag" : "tag bad" }, r.ok ? "pass" : "fail"), ` ${p.package}/${r.name} `,
          r.ok || !r.log ? null : h("button", { class: "btn sm", title: "load the test's example with its inputs, paused where it failed", onclick: () => openTest(loaded, p.package, r, failed?.at ?? r.T) }, "Open"));
      })));
    draw();
    /** @param {import("./load.js").Loaded} l */
    async function runTestsRow(l) {
      const abort = new AbortController();
      tests = { running: true, progress: 0, abort, packages: [] };
      draw();
      const r = await runLoadedTests(l, env, { signal: abort.signal, onProgress: (f) => { tests.progress = f; draw(); } });
      tests = { running: false, progress: 1, abort: null, packages: r };
      draw();
      showDiagnostics();
    }
  }
  /** Loads a failed test's example as a preset with the test's log as the run's inputs, paused at the failing instant. @param {import("./load.js").Loaded} _loaded @param {string} pkg @param {any} result @param {number} at */
  function openTest(_loaded, pkg, result, at) {
    const example = exampleOf(pkg, result.name);
    if (!example) return problem(`test ${result.name}: its example is not known`);
    opening = { inputs: result.log.inputs, seed: result.log.header.seed, at };
    run(() => loadPreset({ packages: input.packages, package: pkg, example, wirePage: false, ...(input.profile ? { profile: input.profile } : {}) }, env));
  }
  /** @param {string} pkg @param {string} name */
  const exampleOf = (pkg, name) => (current?.loaded.packages.find((p) => p.name === pkg)?.loaded.tests ?? []).find((/** @type {any} */ t) => t.name === name)?.example ?? null;

  // ---- the running page ----
  /** @param {import("./load.js").Loaded} loaded */
  async function mount(loaded) {
    const canvas = $("stage");
    const c = /** @type {Current} */ (current);
    // made before the session: onFrame fits the canvas through it, and a frame that ran before a later declaration threw
    const ctx = canvas.getContext("2d");
    c.devices?.stop();
    const session = createSession(loaded, {
      // a release (a Grip, a Control with to, a custom element's commit) is written back into the text: one undo step;
      // a session a remount or a reload replaced writes nothing
      onCommit: (commit) => { if (current === c && c.session === session) editorPanel.write(c, commit); },
      context: canvas.getContext("2d"),
      // the views are set their snapshots as each display frame ends: at most once a frame
      requestFrame: (cb) => requestAnimationFrame((ms) => { cb(ms); if (current === c && c.session === session) c.views?.frame(); }),
      decode: (bytes) => createImageBitmap(new Blob([/** @type {BlobPart} */ (bytes)], { type: "image/png" })),
      onFrame: (snap) => { fit(); stage.showGrips(session); c.views?.mark(); const now = performance.now(); if (now - lastPanels >= PANEL_MS || snap.status.paused) { lastPanels = now; panels(snap); } },
      onProblem: problem,
      onStage: (ds) => listed("stage", ds),
      ...(opening ? { run: { inputs: opening.inputs, seed: opening.seed } } : {}),
    });
    c.session = session;
    session.setView(nav.view);
    // the page's size follows the box in force, which a rebuild can change, and the canvas's CSS size follows the
    // window, so the canvas is fitted on every frame: backed at its CSS size times devicePixelRatio and drawn through
    // a scale from stage units, or one unit a pixel for a profile that asks for whole pixels (stage-scale.js)
    function fit() {
      const size = session.page.size;
      canvas.hidden = !size;
      if (!size) return;
      const ratio = `${size.width} / ${size.height}`;
      if (canvas.style.aspectRatio !== ratio) canvas.style.aspectRatio = ratio;
      const r = canvas.getBoundingClientRect();
      const b = stageBacking({ size, css: { width: r.width, height: r.height }, dpr: window.devicePixelRatio, profile: loaded.composed?.profile });
      if (canvas.width !== b.width || canvas.height !== b.height) { canvas.width = b.width; canvas.height = b.height; }
      canvas.classList.toggle("pixels", b.pixels);
      ctx.setTransform(b.scale[0], 0, 0, b.scale[1], 0, 0);
    }
    fit();
    buildParts(loaded, session);
    buildControls(session);
    mountViews(c, session);
    await session.page.ready;
    // Open on a failed test: paused at the instant the expectation read, not running on
    if (opening) { session.seek(opening.at); opening = null; } else session.start();
    // gamepad and MIDI Controls (forms-74's input-devices.js): they listen once the page is unlocked
    const devices = createInputDevices({ forms: () => session.forms(), control: (n, r, e) => session.control(n, r, e), navigator, requestFrame: (cb) => requestAnimationFrame(cb), report: (d) => refused([d]), locked: () => session.page.locked });
    c.devices = devices;
    devices.start();
    if (session.page.locked) session.page.onUnlock(() => { devices.listen(); }); else devices.listen();
    panels(session.snapshot());
  }

  /** The host's own element for a generated view a layout places: the ones that are one element on this page. */
  const GENERATED = /** @type {Record<string, string>} */ ({ controls: "controls", diagnostics: "diag", editor: "code" });
  /** The heading each of those has in the panes, which says nothing while a layout holds the element. */
  const HEADINGS = /** @type {Record<string, string>} */ ({ diagnostics: "diag-head", editor: "code-head" });
  /**
   * The layout of views (kit/compose's composed `layout`), when the composition has one: each placed view's custom
   * element in tabs, splits and stacks (view-stage.js), in place of the text stage.
   * @param {Current} c @param {ReturnType<typeof createSession>} session
   */
  function mountViews(c, session) {
    c.views?.destroy();
    c.views = null;
    const layout = session.layout;
    // the layout takes the page's main area and the panes move beside it (host.css, #app.has-views); the lock's one
    // gesture is asked for over the views, since the bezel it sat in is put away while it holds nothing
    $("viewcol").hidden = !layout;
    $("app").classList.toggle("has-views", !!layout);
    $(layout ? "views" : "grips").after($("lock"));
    // a generated view the layout places leaves its heading behind in the panes
    const placed = placedGenerated(layout);
    for (const [name, head] of Object.entries(HEADINGS)) $(head).hidden = placed.includes(name);
    if (!layout) return;
    const pkgOf = (/** @type {string} */ part) => { const dialect = c.loaded.composed.parts.find((/** @type {any} */ q) => q.name === part)?.dialect; return c.loaded.packages.find((q) => q.name === dialect); };
    c.views = createViewStage({
      box: $("views"), layout, session, importModule,
      live: () => current === c && c.session === session,
      listed: (ds) => listed("view", ds),
      moduleUrl: (leaf) => {
        const pkg = pkgOf(leaf.part);
        const { url, diagnostics } = pkg ? elementModuleUrl(pkg, leaf.module) : { url: null, diagnostics: [] };
        return { url, ...(url ? {} : { why: diagnostics.length ? `has a module the package does not hold: ${diagnostics.map((d) => `${d.code} ${d.message}`).join("; ")}` : `has no module ${leaf.module} in its package` }) };
      },
      generated: (name) => {
        if (name === "text") return h("pre", { class: "textview", id: "views-text" });
        return Object.hasOwn(GENERATED, name) ? $(GENERATED[name]) : null;
      },
    });
  }

  /** The per-part panels, built once: inputs and param editors keep their focus while the tiles refresh. @param {import("./load.js").Loaded} loaded @param {ReturnType<typeof createSession>} session */
  function buildParts(loaded, session) {
    const snap = session.snapshot();
    fill($("parts"), snap.parts.map((/** @type {any} */ p) => {
      const dialect = loaded.composed.parts.find((/** @type {any} */ q) => q.name === p.part)?.dialect;
      const record = loaded.composed.parts.find((/** @type {any} */ q) => q.name === p.part).record;
      const params = Object.entries(record.params ?? {});
      return h("section", { class: "part", id: `part-${p.part}` },
        h("h3", null, p.part, h("span", { class: "tag" }, dialect)),
        h("div", { class: "tiles", "data-tiles": p.part }),
        params.length ? h("details", { open: true }, h("summary", null, "Params"), h("div", { "data-params": p.part }, paramEditors(session, p, params))) : null,
        h("details", null, h("summary", null, "Traces"), h("div", { "data-traces": p.part })),
        h("details", null, h("summary", null, "State"), h("pre", { class: "state", "data-state": p.part })));
    }));
  }

  /**
   * A part's param editors, showing the run's values (`run.params`, which a rewind changes).
   * @param {ReturnType<typeof createSession>} session @param {any} p  the part's snapshot @param {Array<[string, unknown]>} params  the declarations
   */
  function paramEditors(session, p, params) {
    return params.map(([name, decl]) => paramEditor(name, /** @type {any} */ (decl), session.paramAnnotation(p.part, name, p.state, p.params), (v) => refused(session.setParam(p.part, name, v)), p.params[name]));
  }
  /** After a rewind the run's params may differ from what the editors show: build them again. @param {ReturnType<typeof createSession>} session */
  function refreshParams(session) {
    const c = current;
    if (!c) return;
    for (const p of session.snapshot().parts) {
      const box = document.querySelector(`[data-params="${p.part}"]`);
      const record = c.loaded.composed?.parts.find((/** @type {any} */ q) => q.name === p.part)?.record;
      if (box && record) fill(box, paramEditors(session, p, Object.entries(record.params ?? {})));
    }
  }

  /** The generated controls view: an on-screen form per wired Control, in declaration order. @param {ReturnType<typeof createSession>} session */
  function buildControls(session) {
    const forms = session.forms();
    const data = current ? dataFileOf(current.loaded) : () => null;
    fill($("controls"), forms.map((f) => controlForm(f, (record, phase) => refused(session.control(f.name, record, phase ? { phase } : {})), (on) => session.page.focus(on ? f.name : null), data)));
    $("keys").textContent = forms.map((f) => Object.keys(f.keys ?? {}).length || Array.isArray(f.keys) ? `${f.label ?? f.name}: ${JSON.stringify(f.keys)}` : null).filter(Boolean).join(" · ");
    showLock(session);
  }
  /** The lock overlay, shown while the page waits for its one gesture. @param {ReturnType<typeof createSession>} session */
  function showLock(session) { $("lock").hidden = !session.page.locked; }

  /** @param {import("./session.js").Snapshot} snap */
  function panels(snap) {
    const c = current;
    if (!c?.session) return;
    const { status } = snap;
    $("status").textContent = `${timeLabel(status)}${status.paused ? " (paused)" : ""}${status.view ? ` · ${status.view.part}.${status.view.port}: ${status.view.ops} ops` : ""}`;
    const scrub = $("scrub");
    scrub.max = String(snap.head);
    if (document.activeElement !== scrub) scrub.value = String(status.seconds);
    $("pause").textContent = status.paused ? "Resume" : "Pause";
    const io = {
      series: (/** @type {string} */ k) => c.session?.series.get(k).map((p) => p) ?? [],
      sweep: (/** @type {any} */ x) => c.session?.sweepState(x.part, x.spec) ?? null,
      // the session notifies as the sweep goes, so the panels show its progress; a throw is one reported problem
      runSweep: (/** @type {any} */ x) => { c.session?.sweep(x.part, x.spec).catch((e) => problem(`the sweep threw: ${e instanceof Error ? e.message : e}`)); },
      cancelSweep: (/** @type {any} */ x) => c.session?.cancelSweep(x.part, x.spec),
      element: () => null,
    };
    for (const p of snap.parts) {
      const tiles = document.querySelector(`[data-tiles="${p.part}"]`);
      if (tiles) fill(tiles, p.tiles.map((t) => h("div", { class: "tile" }, h("h4", null, t.title), t.body.map((x) => componentView(withPart(x, p.part), io)))));
      const tr = document.querySelector(`[data-traces="${p.part}"]`);
      if (tr) fill(tr, p.traces.map((t) => h("div", { class: "trace" }, h("span", { class: "k" }, t.path, " ", h("b", null, String(Math.round(t.value * 1000) / 1000))), chart(c.session?.series.get(`${p.part}/${t.path}`).map((q) => ({ x: q.T, y: q.y })) ?? [], { h: 28 }))));
      const st = document.querySelector(`[data-state="${p.part}"]`);
      if (st && st.parentElement?.hasAttribute("open")) st.textContent = JSON.stringify(p.state, null, 1);
    }
    textStage(c, snap);
    // the generated text view, when a layout places it: each part's text, under its name when there are several
    const texts = document.getElementById("views-text");
    if (texts) texts.textContent = snap.parts.map((p) => (snap.parts.length > 1 ? `${p.part}\n` : "") + c.session?.partText(p.part)).join("\n\n");
    // the log grows with every rebuild (a drag logs one a frame): it scrolls in its own box, and follows its newest
    // entry unless a person has scrolled back to read an older one
    const why = $("why"), text = c.session.why();
    if (why.textContent !== text) {
      const follow = why.scrollHeight - why.scrollTop - why.clientHeight < 8;
      why.textContent = text;
      if (follow) why.scrollTop = why.scrollHeight;
    }
    showDiagnostics(snap);
  }

  /** A runs component needs its part for the sweep. @param {any} x @param {string} part */
  function withPart(x, part) { x.part = part; if (x.items) x.items.forEach((/** @type {any} */ i) => withPart(i, part)); return x; }

  /**
   * The stage when nothing draws on the canvas: the UI's custom element when its module loaded, else the text view.
   * Never for a layer, which always draws and has no package to look up by its name.
   * @param {Current} c @param {import("./session.js").Snapshot} snap
   */
  function textStage(c, snap) {
    const box = $("textstage");
    const name = c.loaded.composed.show;
    box.hidden = !!c.session?.page.size || c.loaded.composed.parts.some((/** @type {any} */ q) => q.name === name && q.layer !== undefined);
    if (box.hidden) return;
    const part = snap.parts.find((p) => p.part === name);
    const dialect = c.loaded.composed.parts.find((/** @type {any} */ q) => q.name === name)?.dialect;
    const pkg = c.loaded.packages.find((q) => q.name === dialect);
    const stage = pkg?.loaded.ui?.stage;
    // a layout of views is what the page shows in the text stage's place, unless the part also keeps a custom element stage
    if (c.loaded.composed.layout && !stage?.element) { box.hidden = true; return; }
    if (!part?.state) return;
    if (stage?.element) {
      let el = c.elements.get(stage.element);
      if (el === undefined) {
        c.elements.set(stage.element, null);
        const { url, diagnostics } = pkg ? elementModuleUrl(pkg, String(stage.module)) : { url: null, diagnostics: [] };
        for (const d of diagnostics) problem(`${d.code}: ${d.message}`);
        // the session this element was made for: after a remount or a reload its events reach nothing
        const owner = c.session;
        (url ? importModule(url).then(() => {
          if (customElements.get(stage.element)) {
            const made = document.createElement(stage.element);
            // its wb-control, wb-param and wb-edit, checked against the declarations: logged, or listed with the kit's code
            for (const type of ELEMENT_EVENTS) made.addEventListener(type, (/** @type {CustomEvent} */ ev) => { if (current === c && c.session === owner && owner) listed("stage", owner.element(type, ev.detail)); });
            c.elements.set(stage.element, made);
          } else problem(`${stage.module} did not define <${stage.element}>`); }).catch((e) => problem(`${stage.module} did not load: ${e.message}`)) : Promise.resolve(problem(`no module ${stage.module} in package ${dialect}`)));
      }
      el = c.elements.get(stage.element);
      if (el) {
        // a throw here propagates to the session, which says it once while it repeats
        el.state = part.state; el.params = part.params; el.text = pkg?.loaded.dialect.text(part.state);
        if (el.parentElement !== box) fill(box, el);
        return;
      }
    }
    try { fill(box, h("pre", { class: "textview" }, pkg?.loaded.dialect.text(part.state))); } catch (e) { fill(box, h("pre", { class: "bad" }, `the text view threw: ${e instanceof Error ? e.message : e}`)); }
  }

  /** @param {import("./session.js").Snapshot} [snap] */
  function showDiagnostics(snap) {
    const c = current;
    const status = snap?.status ?? c?.session?.page.status();
    const run = (status?.diagnostics ?? []).map((/** @type {any} */ d) => hostDiagnostic("run", { ...d, text: `${d.code} ${d.part ? `${d.part} ` : ""}at T=${d.T}: ${d.message}` }));
    const page = (status?.page ?? []).map((/** @type {any} */ d) => hostDiagnostic("page", { ...d, text: `${d.code} ${d.message}` }));
    const halted = status?.halted ? [hostDiagnostic("page", { ...status.halted, text: `${status.halted.code} ${status.halted.message} (the frame loop stopped: press Resume)` })] : [];
    const testDiagnostics = tests.packages.flatMap((p) => p.diagnostics).map((/** @type {any} */ d) => hostDiagnostic("tests", d));
    const all = [...hostProblems, ...testDiagnostics, ...(c?.loaded.diagnostics ?? []), ...halted, ...page, ...run];
    const key = JSON.stringify(all.map((d) => d.text));
    if (key === lastDiag) return;
    lastDiag = key;
    $("diag-count").textContent = String(all.length);
    $("diag-count").className = all.some((d) => d.severity === "error") ? "tag bad" : "tag";
    fill($("diag"), diagnosticsView(all));
  }

  // ---- controls ----
  $("pause").onclick = () => { const s = current?.session; if (!s) return; if (s.page.status().halted) { s.start(); s.resume(); } else if (s.page.driver.paused) s.resume(); else s.pause(); };
  $("step").onclick = () => { const s = current?.session; if (s) { s.pause(); s.step(); } };
  $("scrub").oninput = (/** @type {any} */ e) => { const s = current?.session; if (!s) return; s.scrub(Number(e.target.value)); refreshParams(s); };
  $("profile").onchange = (/** @type {any} */ e) => { input.profile = e.target.value; if (input.glue || current) loadGlue(); };
  /** @param {KeyboardEvent} e */
  const onKey = (e) => {
    const t = /** @type {HTMLElement} */ (e.target);
    if (["INPUT", "SELECT", "TEXTAREA"].includes(t.tagName) && t.getAttribute("type") !== "range") return;
    if (current?.session?.key(e)) { e.preventDefault(); return; }
    stage.key(e);
  };
  addEventListener("keydown", onKey);
  addEventListener("keyup", onKey);
  // focus leaves the page: every held Control is let go, so nothing sticks down (requirement 13)
  addEventListener("blur", () => { nav.space(false); current?.session?.page.blur(); });
  // one gesture unlocks everything: focus, the hooks a Control needs (MIDI), and the run (requirement 13)
  $("lock").onclick = () => { const s = current?.session; if (!s) return; s.page.unlock(); $("stage").focus?.(); showLock(s); };

  // ---- uploads ----
  $("up-folder").onchange = async (/** @type {any} */ e) => {
    const files = /** @type {File[]} */ ([...e.target.files]);
    const entries = await Promise.all(files.map(async (f) => ({ path: f.webkitRelativePath || f.name, content: contentOf(f.webkitRelativePath || f.name, await f.arrayBuffer()) })));
    const g = groupUpload(entries);
    hostProblems.push(...g.diagnostics);
    input.packages = { ...input.packages, ...g.packages };
    if (g.glue) input.glue = g.glue;
    else if (g.glues.length > 1) problem(`the folder holds several glue files (${g.glues.join(", ")}) and none is workbench.js: pick one with Glue file`);
    await loadGlue();
  };
  $("up-bundle").onchange = async (/** @type {any} */ e) => {
    for (const f of /** @type {File[]} */ ([...e.target.files])) {
      const b = packageFromBundle(await f.text());
      if (b.files) input.packages = { ...input.packages, [b.label]: b.files };
      else { hostProblems.push(...b.diagnostics); }
    }
    await loadGlue();
  };
  $("up-glue").onchange = async (/** @type {any} */ e) => {
    const f = /** @type {File | undefined} */ (e.target.files?.[0]);
    if (!f) return;
    const g = glueOf(f.name, new Uint8Array(await f.arrayBuffer()));
    hostProblems.push(...g.diagnostics);
    if (g.glue) { input.glue = g.glue; await loadGlue(); } else showDiagnostics();
  };

  // ---- the URL ----
  (async () => {
    const q = parseQuery(location.search);
    if (q.profile) { input.profile = q.profile; $("profile").value = q.profile; }
    if (q.workbench) {
      const url = new URL(q.workbench, location.href).href;
      const g = await fetchGlue(url, fresh);
      hostProblems.push(...g.diagnostics);
      input.glue = g.glue;
      const dirs = q.packages.length ? q.packages.map((p) => new URL(p, location.href).href) : g.glue ? importedPackages(g.glue.text).map((n) => new URL(`${n}/`, url).href) : [];
      for (const dir of dirs) { const p = await fetchPackage(dir, fresh); hostProblems.push(...p.diagnostics); input.packages[p.label] = p.files; }
    } else if (q.packages.length) {
      for (const d of q.packages) { const dir = new URL(d, location.href).href; const p = await fetchPackage(dir, fresh); hostProblems.push(...p.diagnostics); input.packages[p.label] = p.files; }
    }
    if (q.preset && input.packages) {
      const [pkg, ...rest] = q.preset.split("/");
      await run(() => loadPreset({ packages: input.packages, package: pkg, example: rest.join("/"), ...(input.profile ? { profile: input.profile } : {}) }, env));
    } else if (q.workbench || q.packages.length) await loadGlue();
    else { $("status").textContent = "load a workbench: ?workbench=<glue>&packages=<dirs>, or upload"; showDiagnostics(); }
  })();
}
