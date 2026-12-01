import test from "node:test";
import assert from "node:assert/strict";
import { runStatus, readPage, askClaude, reporter, runProbe, RESULT_DOC } from "../probe.js";

/** An element stand-in. @param {Record<string, any>} [more] */
const el = (more = {}) => ({ textContent: "", disabled: false, ...more });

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

/** @param {{ tool?: boolean, reject?: any, limits?: any }} [o] */
function fakeSample(o = {}) {
  /** @type {any[]} */
  const calls = [];
  const sample = Object.assign(async (/** @type {string} */ prompt, /** @type {any} */ options) => {
    calls.push({ prompt, options });
    if (o.tool !== false) options.tools[0].execute({ a: 4321, b: 1234 }, {});
    if (o.reject) throw o.reject;
    return { text: "5555", truncated: false, modelTierApplied: "quick" };
  }, { limits: async () => o.limits ?? { maxPromptBytes: 262144, tools: { maxCount: 8 } } });
  return { sample, calls };
}

test("askClaude records the limits, the tool run and the answer, on the quick tier", async () => {
  const { sample, calls } = fakeSample();
  const got = await askClaude({ use: async () => sample });
  assert.equal(got.capability, "present");
  assert.equal(got.limits.maxPromptBytes, 262144);
  assert.equal(got.toolRan, true);
  assert.deepEqual(got.toolCalls, [{ a: 4321, b: 1234 }]);
  assert.equal(got.answer, "5555");
  assert.equal(calls[0].options.modelTier, "quick");
  assert.equal("cache" in calls[0].options, false);
});

test("askClaude records an error's code, and a tool that did not run", async () => {
  const { sample } = fakeSample({ tool: false, reject: { code: "not_granted", message: "no" } });
  const got = await askClaude({ use: async () => sample });
  assert.deepEqual(got.error, { code: "not_granted", message: "no" });
  assert.equal(got.toolRan, false);
  assert.equal("answer" in got, false);
});

test("askClaude says when there is no claude, or no sample", async () => {
  assert.equal((await askClaude(undefined)).capability, "no window.claude");
  assert.equal((await askClaude({ use: async () => null })).capability, "absent");
});

test("reporter writes one at a time to probe/results, as plain JSON, and records a refused write", async () => {
  assert.equal(RESULT_DOC, "probe/results");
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
  assert.deepEqual(log, ["start probe/results 1", "end 1", "start probe/results 2", "end 2"]);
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

test("the Ask button records one sample call in the result", async () => {
  const { sample } = fakeSample();
  const t = env({ claude: { use: async (/** @type {string} */ name) => (name === "sample" ? sample : null) } });
  const probe = await runProbe(t.env);
  assert.equal(probe.result.db, "absent");
  await t.doc.byId["probe-ask"].onclick();
  assert.equal(probe.result.sample.toolRan, true);
  assert.match(t.doc.byId["probe-out"].textContent, /"answer": "5555"/);
  assert.equal(t.doc.byId["probe-ask"].disabled, false);
});
