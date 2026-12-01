import test from "node:test";
import assert from "node:assert/strict";
import { runStatus, readPage, reporter, runProbe, summary, RESULT_DOC } from "../probe.js";

/** An element stand-in. @param {Record<string, any>} [more] */
const el = (more = {}) => ({ textContent: "", disabled: false, dataset: {}, ...more });

/** A page with a status line and diagnostics. @param {string} status @param {Array<[string, string, string]>} [diags]  source, severity, text */
function page(status, diags = []) {
  const byId = /** @type {Record<string, any>} */ ({ status: el({ textContent: status }), "probe-ask": el(), "probe-state": el(), "probe-out": el() });
  const nodes = diags.map(([source, severity, text]) => ({
    textContent: text,
    classList: { contains: (/** @type {string} */ c) => c === severity },
    closest: () => ({ querySelector: () => ({ firstChild: { textContent: source } }) }),
  }));
  return { byId, getElementById: (/** @type {string} */ id) => byId[id] ?? null, querySelectorAll: (/** @type {string} */ s) => (s === "#diag .diag" ? nodes : []) };
}

test("runStatus reads the kit page's status line", () => {
  assert.equal(runStatus("T 0.00 s"), "running");
  assert.equal(runStatus("after 0 inputs (paused)"), "running");
  assert.equal(runStatus("did not build: see the diagnostics"), "failed");
  assert.equal(runStatus("built, not run: see the diagnostics"), "failed");
  assert.equal(runStatus("load a workbench: …"), "failed");
  assert.equal(runStatus("starting…"), "pending");
  assert.equal(runStatus("loading…"), "pending");
});

test("readPage lists the diagnostics with their source and severity", () => {
  const got = readPage(page("T 1.00 s", [["file", "error", "H005 no"], ["composition", "warning", "LOAD hm"]]));
  assert.equal(got.run, "running");
  assert.deepEqual(got.diagnostics, [{ source: "file", severity: "error", text: "H005 no" }, { source: "composition", severity: "warning", text: "LOAD hm" }]);
});

/** A sample stand-in that runs the tool once. */
const fakeSample = () => Object.assign(async (/** @type {string} */ _prompt, /** @type {any} */ options) => {
  await options.tools[0].execute({ code: "return (await wb.numbers()).length;" }, {});
  return { text: "34515", truncated: false };
}, { limits: async () => ({}) });

test("reporter writes one at a time to probe/code-results, as plain JSON, and records a refused write", async () => {
  assert.equal(RESULT_DOC, "probe/code-results");
  /** @type {string[]} */
  const log = [];
  let n = 0;
  const db = { doc: (/** @type {string} */ path) => ({ set: async (/** @type {any} */ data) => {
    log.push(`start ${path} ${data.n}`);
    await Promise.resolve();
    log.push(`end ${data.n}`);
    if (++n === 2) throw { code: "invalid_argument", message: "refused" };
    assert.equal("gone" in data, false);
  } }) };
  /** @type {string[]} */
  const failed = [];
  const write = reporter(db, (why) => failed.push(why));
  await Promise.all([write({ n: 1, gone: undefined }), write({ n: 2 })]);
  assert.deepEqual(log, ["start probe/code-results 1", "end 1", "start probe/code-results 2", "end 2"]);
  assert.deepEqual(failed, ["invalid_argument: refused"]);
});

/** @param {{ claude?: any, status?: string, load?: () => Promise<any>, diags?: Array<[string, string, string]> }} o */
function env(o) {
  const doc = page("starting…", o.diags);
  /** @type {any[]} */
  const started = [];
  let clock = 0;
  return {
    doc, started,
    env: {
      document: /** @type {any} */ (doc),
      claude: o.claude,
      userAgent: "test agent",
      search: "?workbench=w.js",
      errors: /** @type {string[]} */ ([]),
      importModule: async () => ({}),
      loadStart: o.load ?? (async () => (/** @type {any} */ x) => { started.push(x); doc.byId.status.textContent = o.status ?? "T 0.00 s"; }),
      now: () => (clock += 10),
      sleep: async () => {},
      styled: () => true,
      loadKit: async () => { throw new Error("no kit here"); },
      makeUrl: (/** @type {string} */ text) => `data:text/javascript,${encodeURIComponent(text)}`,
      fetchFn: async () => /** @type {any} */ ({ ok: false, status: 404 }),
    },
  };
}

test("runProbe starts the kit with the search given and reports what happened to the db", async () => {
  /** @type {any[]} */
  const written = [];
  const claude = { use: async (/** @type {string} */ name) => (name === "db" ? { doc: () => ({ set: async (/** @type {any} */ d) => { written.push(d); } }) } : null) };
  const t = env({ claude });
  const probe = await runProbe(t.env);
  assert.equal(t.started[0].search, "?workbench=w.js");
  assert.equal(typeof t.started[0].importModule, "function");
  const last = written.at(-1);
  assert.equal(last.run, "running");
  assert.equal(last.db, "present");
  assert.equal(last.userAgent, "test agent");
  assert.equal(last.stylesheet, true);
  assert.ok(last.loadMs > 0);
  assert.deepEqual(last.diagnostics, []);
  assert.deepEqual(last.errors, []);
  assert.match(t.doc.byId["probe-out"].textContent, /"run": "running"/);
  assert.equal(t.doc.byId["probe-ask"].disabled, false);
  // an error after the load is written too
  t.env.errors.push("late: boom");
  await probe.update();
  assert.deepEqual(written.at(-1).errors, ["late: boom"]);
});

test("runProbe works where claude is absent: the run is shown, nothing is written, Ask is disabled", async () => {
  const t = env({ claude: undefined });
  await runProbe(t.env);
  assert.equal(t.started.length, 1);
  assert.match(t.doc.byId["probe-out"].textContent, /"db": "no window.claude"/);
  assert.match(t.doc.byId["probe-out"].textContent, /"run": "running"/);
  assert.equal(t.doc.byId["probe-ask"].disabled, true);
});

test("runProbe reports a kit that does not load, and a run that never settles", async () => {
  const broken = env({ load: async () => { throw new Error("Importing a module script failed"); } });
  const a = await runProbe(broken.env);
  assert.equal(a.result.run, "not loaded");
  assert.match(a.result.loadError, /Importing a module script failed/);
  const stuck = env({ status: "loading…" });
  const b = await runProbe(stuck.env);
  assert.equal(b.result.run, "timed out");
});

test("runProbe tries the async evaluation and the wb calls on load, with no click, and writes as it goes", async () => {
  /** @type {any[]} */
  const written = [];
  const claude = { use: async (/** @type {string} */ name) => (name === "db" ? { doc: () => ({ set: async (/** @type {any} */ d) => { written.push(d); } }) } : null) };
  const t = env({ claude });
  const { result } = await runProbe(t.env);
  assert.equal(result.evalAsync.ok, true);
  assert.equal(result.wb.files.ok, false);
  assert.match(result.wb.files.error.message, /no kit here/);
  // the load's result is saved before anything that could stop the page
  assert.ok(written.some((d) => d.run === "running" && !d.evalAsync), "written before the evaluation");
  assert.ok(written.some((d) => d.evalAsync && !d.wb), "written before the wb calls");
  assert.deepEqual(written.at(-1).wb, result.wb);
  assert.equal("sample" in result, false);
  assert.match(t.doc.byId["probe-state"].textContent, /^done: run running, async eval ok, wb files failed/);
  assert.equal(t.doc.byId["probe-state"].dataset.done, "yes");
});

test("runProbe records a refused evaluation", async () => {
  const t = env({});
  const { result } = await runProbe({ ...t.env, makeFunction: () => { throw new EvalError("no eval"); } });
  assert.equal(result.evalAsync.ok, false);
  assert.match(t.doc.byId["probe-state"].textContent, /async eval EvalError/);
});

test("summary says each answer in a line", () => {
  assert.equal(summary({ run: "running", evalAsync: { ok: true }, wb: { open: { ok: true, ms: 10.4 }, play: { ok: true, ms: 200 } } }), "run running, async eval ok, wb open 10 ms, wb play 200 ms");
  assert.equal(summary({ run: "failed", evalAsync: { ok: false, value: "7" }, wb: { check: { ok: false, ms: 1 } } }), "run failed, async eval wrong value, wb check failed");
});

test("the Ask button records one sample call in the result", async () => {
  const sample = fakeSample();
  const t = env({ claude: { use: async (/** @type {string} */ name) => (name === "sample" ? sample : null) } });
  const probe = await runProbe(t.env);
  assert.equal(probe.result.db, "absent");
  await t.doc.byId["probe-ask"].onclick();
  assert.equal(probe.result.sample.toolRan, true);
  assert.equal(probe.result.sample.toolCalls[0].returned, "4");
  assert.match(t.doc.byId["probe-out"].textContent, /"answer": "34515"/);
  assert.equal(t.doc.byId["probe-ask"].disabled, false);
});
