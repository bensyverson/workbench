// Probes from the review of d996e83 (ctx.warn, held lowering, S301 for holders, sayNoParams). Each is red against
// that commit and skipped until its finding is fixed; the skip names the finding.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { defineDialect, defineGrammar, exact, name, lambda, run } from "../index.js";
import { tone, router } from "../fixtures/holders.js";
import { compose } from "../../compose/index.js";

/** @param {Array<{ code: string }>} ds */
const codes = (ds) => ds.map((d) => d.code);

/**
 * Runs `body` (module code that may use `run` and `tone`) in a child Node, so a hang is a timeout, not a stuck suite.
 * @param {string} body @returns {{ status: number | null, signal: string | null, stdout: string }}
 */
function inChild(body) {
  const index = new URL("../index.js", import.meta.url).href;
  const holders = new URL("../fixtures/holders.js", import.meta.url).href;
  const code = `import { run } from ${JSON.stringify(index)}; import { tone } from ${JSON.stringify(holders)};\n${body}`;
  const r = spawnSync(process.execPath, ["--input-type=module", "-e", code], { timeout: 5000, encoding: "utf8" });
  return { status: r.status, signal: r.signal, stdout: r.stdout };
}

// ---- sayNoParams: the second run of the file's code ----

test("a failing read of $ used as a loop step still ends: the probe run's 0 must not hang run", () => {
  // One Program, in a language WITH params: before d996e83 the read threw B003 on the first pass and run returned.
  const r = inChild(`
    const t = tone();
    const built = run(($) => { const p = t("t").param("n", { value: 1 }); for (let x = 0; x < 3; x += $.step) p.voice("v" + x, { ratio: 1 }); return p; });
    console.log(built.diagnostics.map((d) => d.code).join(","));
  `);
  assert.equal(r.signal, null, "run hung: killed by the 5 s timeout");
  assert.equal(r.stdout.trim(), "B003");
});

test("a file whose language has params runs its code once for a failing read of $", () => {
  let calls = 0;
  const built = run(($) => { calls++; const p = /** @type {any} */ (tone()("t")); void $.n; return p; });
  assert.deepEqual(codes(built.diagnostics), ["B003"]);
  assert.equal(calls, 1, "the file's code ran a second time, for a language that has params");
});

// ---- a Dialect whose environment throws ----

const boom = () => defineGrammar(defineDialect(/** @type {any} */ ({
  name: "boom", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: { shade: { params: ["f64"], returns: "f64", space: "plain" } }, state: { t: "f64" }, text: () => "",
  environment: () => { throw new Error("env boom"); },
})), { root: "boom", constructs: { boom: { opens: [name()], slots: { shade: { kind: "decl", args: [lambda("shade")] } } } } });

test("a holder's check() and run report, not throw, when a held Program's Dialect throws while lowering", () => {
  // alone, the Program checks clean: nothing lowers it
  assert.deepEqual(/** @type {any} */ (boom()("a")).check(), []);
  assert.doesNotThrow(() => /** @type {any} */ (router()("mix")).instrument(boom()("a")).check());
  assert.doesNotThrow(() => run(() => /** @type {any} */ (router()("mix")).instrument(boom()("a"))));
});

// ---- kit/compose: a holder part ----

test("kit/compose reports a held part's S301 once, though its holder is a part too", { skip: "review d996e83 finding 4: analyzeHeld's S301 and compose's own valueReadsOf both report it" }, () => {
  const lead = /** @type {any} */ (tone()("lead"));
  const mix = /** @type {any} */ (router()("mix")).instrument(lead);
  void (lead.out.level + 1);
  const ds = compose("c").part(mix).part(lead).show(mix).check({ runtimes: [] });
  assert.deepEqual(codes(ds).filter((c) => c === "S301"), ["S301"]);
});

test("kit/compose reports a held part's lowering error once, though its holder is a part too", { skip: "review d996e83 finding 4: the holder's analyze now lowers the held part, and compose lowers it again as a part" }, () => {
  const picture = defineGrammar(defineDialect(/** @type {any} */ ({
    name: "picture", numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
    slots: { shade: { params: ["f64"], returns: "f64", space: "plain" } }, state: { t: "f64" }, text: () => "",
  })), { root: "picture", constructs: { picture: { opens: [name()], slots: { shade: { kind: "decl", args: [lambda("shade")] } } } } });
  const art = /** @type {any} */ (picture("art")).shade((/** @type {any} */ x) => x.nothing);
  const mix = /** @type {any} */ (router()("mix")).instrument(art);
  const ds = compose("c").part(mix).part(art).show(mix).check({ runtimes: [] });
  assert.deepEqual(codes(ds).filter((c) => c.startsWith("L")), ["L002"]);
});
