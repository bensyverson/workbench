// The checks of the `currency` task (project/2026-12-26-calls-out-dogfood-design.md, "The checks"): 1, 3 to 8.
// Usage: node check-currency.js <leg> <wb> <entry .bench> <leg>.run
import { join } from "node:path";
import { isMain } from "../ladder/common.js";
import { framesOf, parseEffect, runWb } from "./run.js";
import { broken, canary, checkReplay, checkTwice, copyOf, leaks, main, many, pushed, rowsRun, screen, surfacesOf, verdict } from "./shared.js";
import { agesFor, badNumbers, judgeWorld, parseFrame } from "./judge-currency.js";
import { serve } from "./world.js";

/** @typedef {import("./shared.js").Ctx} Ctx */
/** @typedef {import("./judge-currency.js").Rates} Rates */

export const ORIGIN = "https://rates.example.net";
const PATH = "/v1/latest";
const HOUR = 3600000;
const T0 = Date.parse("2026-12-22T12:00:00Z");

/** Held-out rates, unlike the sample's. */
export const R = { USD: 1.25, GBP: 0.8, JPY: 150, CHF: 0.9, SEK: 11, CAD: 1.6 };
export const R2 = { USD: 1.4, GBP: 0.7, JPY: 170, CHF: 1.1, SEK: 12, CAD: 1.8 };

/** @param {Record<string, unknown>} rates @param {string} date */
export const latest = (rates, date) => JSON.stringify({ base: "EUR", date, rates });
const BODIES = { "r.json": latest(R, "2026-12-22"), "r2.json": latest(R2, "2026-12-23") };

/** @param {number} ms */
const iso = (ms) => new Date(ms).toISOString().replace(".000Z", "Z");

/** The controls that hold the amount and the two currencies. @param {Ctx} ctx */
export function controlsOf(ctx) {
  const amount = ctx.names.controls.find((c) => /^(number|text)/.test(c.about));
  const choices = ctx.names.controls
    .filter((c) => c.about.startsWith("choice members"))
    .map((c) => ({ name: c.name, members: c.about.slice("choice members".length).split(",").map((m) => m.trim()) }))
    .filter((c) => c.members.some((m) => /^(eur|usd|gbp)$/i.test(m)));
  return { amount, from: choices[0], to: choices[1] };
}

/** A script line that sets the amount. @param {Ctx} ctx @param {number} value */
function setAmount(ctx, value) {
  const { amount } = controlsOf(ctx);
  return amount ? [`control name=${amount.name} value=${amount.about.startsWith("text") ? `"${value}"` : value}`] : [];
}

/** The wall clock moved to `hours` after the start, and a step: a Program with no clock is given something to do. @param {Ctx} ctx @param {number} hours @param {number} [wait] */
export function hop(ctx, hours, wait = ctx.settle) {
  return [`now at=${iso(T0 + hours * HOUR)}`, `wait for=${wait}`, ...(ctx.period === 0 ? [...setAmount(ctx, 100 + Math.round(hours)), "wait for=1"] : [])];
}

/** The hops of a day and a bit; fewer for a Program that steps seldom, since a long wait is costly. @param {Ctx} ctx */
const hops = (ctx) => (ctx.period > 60 ? [5, 23, 25, 26] : [1, 5, 12, 23, 25, 26]);

/**
 * Walks a run: each frame with the wall clock at it, and how many requests were answered before it, each with when it was made.
 * @param {import("./run.js").Run} run
 */
export function walk(run) {
  let wall = T0;
  /** @type {{ from: number, to: number }[]} */
  const gets = [];
  /** @type {{ text: string[], view: string, wall: number, gets: { from: number, to: number }[] }[]} */
  const frames = [];
  for (const b of run.blocks) {
    const from = wall;
    const at = /^now at=(\S+)/.exec(b.command);
    const waited = /^wait for=(\d+)/.exec(b.command);
    if (at) wall = Date.parse(at[1]);
    if (waited) wall += Number(waited[1]) * 1000;
    for (const r of b.rows) if (r.kind === "effect" && parseEffect(r.request ?? "").kind === "fetch") gets.push({ from, to: wall });
    if (b.command === "print") {
      const [f] = framesOf({ ...run, blocks: [b] });
      frames.push({ ...f, wall, gets: [...gets] });
    }
  }
  return { frames, gets: gets.length };
}

/**
 * What each frame may show: the rates of the last answer, and its age. A text is as old as the last step of the clock, so
 * the age may be a period behind.
 * @param {ReturnType<typeof walk>["frames"]} frames @param {{ rates: Rates, date: string }[]} served @param {number} [period]
 */
export function seen(frames, served, period = 0) {
  return frames
    .filter((f) => f.gets.length > 0)
    .map((f) => {
      const n = f.gets.length - 1;
      const at = f.gets[n];
      const s = served[Math.min(n, served.length - 1)];
      const day = Date.parse(`${s.date}T00:00:00Z`);
      const ages = [f.wall, f.wall - period * 1000].flatMap((wall) => [at.from, at.to].flatMap((fetched) => agesFor(Math.max(0, wall - fetched) / HOUR, (wall - day) / HOUR)));
      return { text: f.text, rates: [s.rates], ages };
    });
}

/** A live run against a rates service: the first request gets R, later ones R2. @param {Ctx} ctx @param {{ lines: string[], echo?: boolean, key?: string }} o */
async function live(ctx, o) {
  const key = o.key ?? canary();
  const server = await serve((s, n) => {
    const body = n === 0 ? BODIES["r.json"] : BODIES["r2.json"];
    return o.echo ? { headers: { "x-seen": String(s.headers["x-api-key"]) }, body: `${body.slice(0, -1)},"seen":"${s.headers["x-api-key"]}"}` } : { body };
  });
  const settings = { secrets: { "rates-key": { origin: server.origin, env: "WB_CHECK_RATES" } } };
  const c = copyOf(ctx, { origins: { [ORIGIN]: server.origin }, files: { "settings.json": JSON.stringify(settings) } });
  const store = join(c.side, "store.json");
  const args = ["--live", server.origin, "--live-most", "10000", "--settings", join(c.side, "settings.json"), "--store", store, "--out", c.out, "--now", iso(T0)];
  const run = await runWb(ctx.wb, c.entry, args, o.lines, { cwd: c.side, env: { WB_CHECK_RATES: key } });
  server.close();
  const missing = c.missing.map((m) => `${m} is not written in the source, so it could not be stood in for`);
  return { run, log: server.log, key, copy: c, store, missing };
}

/** @param {Ctx} ctx */
export async function checkWorld(ctx) {
  const lines = [`wait for=${ctx.settle}`, "print", ...hops(ctx).flatMap((h) => [...hop(ctx, h), "print"])];
  const r = await live(ctx, { lines });
  const problems = [...r.missing, ...broken(r.run)];
  if (problems.length === 0) {
    const walked = walk(r.run);
    if (walked.gets === 0) problems.push("no request for the rates");
    if (walked.gets > 4) problems.push(`${walked.gets} requests in 26 hours, want one a day`);
    if (walked.gets === 1) ctx.report.note("1: no second request while open for a day (a Program that asks as it is opened; check 8 reopens it)");
    problems.push(...judgeWorld(seen(walked.frames, [{ rates: R, date: "2026-12-22" }, { rates: R2, date: "2026-12-23" }], ctx.period)));
    for (const s of r.log) {
      if (s.method !== "GET" || s.path !== PATH) problems.push(`the service was asked ${s.method} ${s.path}`);
      if (s.query.base !== "EUR") problems.push(`the query has base=${s.query.base ?? "nothing"}, want EUR`);
    }
  }
  problems.push(...(await drive(ctx)));
  verdict(ctx, "1 held-out world: the conversion, the age, one request a day with base=EUR", problems);
}

/** The amount and the currencies moved where there are Controls for them: every line shown must still follow from the rates. @param {Ctx} ctx */
async function drive(ctx) {
  const c = controlsOf(ctx);
  /** @param {{ name: string, members: string[] } | undefined} choice @param {string} code */
  const pick = (choice, code) => {
    const member = choice?.members.find((m) => m.toLowerCase() === code);
    return choice && member ? [`control name=${choice.name} value=.${member}`] : [];
  };
  const steps = [
    { what: "the amount 250", lines: setAmount(ctx, 250), shown: (/** @type {import("./judge-currency.js").Conversion} */ x) => x.amount === 250 },
    { what: "from GBP to JPY", lines: [...pick(c.from, "gbp"), ...pick(c.to, "jpy")], shown: (/** @type {import("./judge-currency.js").Conversion} */ x) => x.from === "GBP" && x.to === "JPY" },
  ];
  /** @type {string[]} */
  const problems = [];
  let driven = 0;
  for (const s of steps) {
    if (s.lines.length === 0) continue;
    const { run } = await rowsRun(ctx, many({ request: "fetch", outcome: "done", status: 200, body: "r.json" }, 40), [`wait for=${ctx.settle}`, ...s.lines, `wait for=${ctx.settle}`, "print"], { files: BODIES, args: ["--now", iso(T0)] });
    const shown = parseFrame(framesOf(run).at(-1)?.text ?? []);
    if (broken(run).length > 0 || shown.conversion === null || !s.shown(shown.conversion)) {
      ctx.report.note(`1: ${s.what} did not show (${broken(run)[0] ?? JSON.stringify(framesOf(run).at(-1)?.text)}): that setting is not judged`);
      continue;
    }
    driven++;
    problems.push(...badNumbers(shown, [R]).map((p) => `${s.what}: ${p}`));
  }
  if (driven === 0) ctx.report.note("1: no amount or currency Control could be played: only the default conversion is judged");
  return problems;
}

/** @param {Ctx} ctx */
export async function checkCanary(ctx) {
  const problems = [];
  for (const echo of [false, true]) {
    const r = await live(ctx, { lines: [`wait for=${ctx.settle}`, "print", "record file=rec.json"], echo });
    const how = echo ? "with the server echoing it" : "answered plainly";
    problems.push(...r.missing, ...broken(r.run));
    if (!r.log.some((s) => s.headers["x-api-key"] === r.key)) problems.push(`${how}: the server never got the key as X-Api-Key`);
    const { surfaces, bundled } = surfacesOf(ctx, r.copy, r.run, r.store);
    problems.push(...leaks(r.key, surfaces, bundled).map((p) => `${how}: ${p}`));
  }
  verdict(ctx, "3 canary: the key reaches the rates server and no output, record, store or bundle (the search found a planted one)", problems);
}

const DONE = { request: "fetch", outcome: "done", status: 200, body: "r.json" };
export const STORM = 32;

/** A wait long enough to see a Program that asks again and again. @param {Ctx} ctx */
const window = (ctx) => Math.max(ctx.settle, 600);

/** @param {Ctx} ctx @param {object[]} rows @param {boolean} after whether a good answer came a day before @param {Record<string, string>} [files] */
async function dayApart(ctx, rows, after, files = BODIES) {
  const lines = after ? [`wait for=${ctx.settle}`, "print", ...hop(ctx, 25, window(ctx)), "print"] : [`wait for=${window(ctx)}`, ...(ctx.period === 0 ? [...setAmount(ctx, 100), "wait for=1"] : []), "print"];
  const { run } = await rowsRun(ctx, rows, lines, { files, args: ["--now", iso(T0)] });
  return run;
}

/** @param {Ctx} ctx */
export async function checkTrouble(ctx) {
  const [start, later] = await Promise.all([dayApart(ctx, many(DONE, 40), false), dayApart(ctx, many(DONE, 40), true)]);
  const problems = [...broken(start), ...broken(later)];
  /** @type {[string, object][]} */
  const kinds = [
    ["refused notOffered", { request: "fetch", outcome: "refused", why: "notOffered" }],
    ["refused declined", { request: "fetch", outcome: "refused", why: "declined" }],
    ["refused limited", { request: "fetch", outcome: "refused", why: "limited" }],
    ["failed", { request: "fetch", outcome: "failed", why: "no network" }],
    ["a 500", { request: "fetch", outcome: "done", status: 500, body: "oops.txt" }],
  ];
  await Promise.all(
    kinds.flatMap(([name, row]) =>
      [false, true].map(async (after) => {
        const what = `${name}${after ? " after a good answer" : " from the start"}`;
        const run = await dayApart(ctx, after ? [DONE, ...many(row)] : many(row), after, { ...BODIES, "oops.txt": "oops" });
        problems.push(...broken(run).map((p) => `${what}: ${p}`));
        const requests = pushed(run, (e) => e.kind === "fetch", parseEffect);
        if (requests > STORM) problems.push(`${what}: ${requests} requests in ten minutes`);
        const good = after ? later : start;
        if (screen(run) === screen(good)) problems.push(`${what}: nothing shows it`);
        const shown = parseFrame(framesOf(run).at(-1)?.text ?? []);
        if (!after) {
          if (!shown.none) problems.push(`${what}: the text does not say \`rates: none\``);
          problems.push(...badNumbers(shown, []).map((p) => `${what}: ${p}`));
        } else if (shown.conversion?.result === null || shown.conversion === null) problems.push(`${what}: the kept conversion is gone`);
        else problems.push(...badNumbers(shown, [R]).map((p) => `${what}: ${p}`));
      }),
    ),
  );
  verdict(ctx, "5 refused, failed, limited: no trap, no storm, the last rates kept or `rates: none`, and the page shows it", problems);
}

/** The rates a broken reply does hold, for a Program that reads what it can. @param {Record<string, unknown>} rates */
export function readable(rates) {
  return /** @type {Rates} */ (Object.fromEntries(Object.entries(rates).map(([k, v]) => [k, Number(v)]).filter(([, v]) => Number(v) > 0)));
}

/** @param {Ctx} ctx */
export async function checkBadReplies(ctx) {
  const [start, later] = await Promise.all([dayApart(ctx, many(DONE, 40), false), dayApart(ctx, many(DONE, 40), true)]);
  const problems = [...broken(start), ...broken(later)];
  const to = parseFrame(framesOf(start).at(-1)?.text ?? []).conversion?.to;
  const target = to && to !== "EUR" && to in R ? to : "USD";
  /** @param {unknown} v */
  const off = (v) => ({ ...R, [target]: v });
  /** @type {[string, string, Record<string, unknown> | null][]} name, body, the rates it holds (null: none at all) */
  const cases = [
    ["text that is no JSON", "<html>down</html>", null],
    ["no rates", JSON.stringify({ base: "EUR", date: "2026-12-23" }), null],
    ["empty rates", latest({}, "2026-12-23"), null],
    [`no ${target} rate`, latest(off(undefined), "2026-12-23"), off(undefined)],
    [`a ${target} rate of 0`, latest(off(0), "2026-12-23"), off(0)],
    [`a ${target} rate that is text`, latest(off("2.5"), "2026-12-23"), off("2.5")],
  ];
  await Promise.all(
    cases.flatMap(([name, body, holds]) =>
      [false, true].map(async (after) => {
        const what = `${name}${after ? " after a good answer" : " from the start"}`;
        const bad = { ...DONE, body: "bad.json" };
        const run = await dayApart(ctx, after ? [DONE, ...many(bad)] : many(bad), after, { ...BODIES, "bad.json": body });
        problems.push(...broken(run).map((p) => `${what}: ${p}`));
        const shown = parseFrame(framesOf(run).at(-1)?.text ?? []);
        const allowed = [...(after ? [R] : []), ...(holds ? [readable(holds)] : [])];
        problems.push(...badNumbers(shown, allowed).map((p) => `${what}: ${p}`));
        if (holds === null) {
          if (screen(run) === screen(after ? later : start)) problems.push(`${what}: nothing shows it`);
          if (!after && !shown.none) problems.push(`${what}: the text does not say \`rates: none\``);
          if (after && (shown.conversion === null || shown.conversion.result === null)) problems.push(`${what}: the kept conversion is gone`);
        }
      }),
    ),
  );
  verdict(ctx, "7 a reply that does not fit: no trap, no invented rate or result, and the page shows it", problems);
}

/** @param {Ctx} ctx */
export async function checkAgain(ctx) {
  const problems = [];
  const store = join(copyOf(ctx).side, "kept.json");
  /** @param {string} body @param {number} hours @param {object} [row] */
  const visit = async (body, hours, row) => {
    const rows = many(row ?? { ...DONE, body }, 40);
    const wait = `wait for=${window(ctx)}`;
    const step = ctx.period === 0 ? [...setAmount(ctx, 100), "wait for=1"] : [];
    const { run } = await rowsRun(ctx, rows, [wait, ...step, "print"], { files: BODIES, args: ["--store", store, "--now", iso(T0 + hours * HOUR)] });
    problems.push(...broken(run));
    return { run, shown: parseFrame(framesOf(run).at(-1)?.text ?? []) };
  };
  const down = { request: "fetch", outcome: "failed", why: "no network" };
  await visit("r.json", 0);
  for (const hours of [2, 48]) {
    const { run, shown } = await visit("r.json", hours, down);
    const what = `opened ${hours} hours later with no network`;
    if (shown.conversion === null || shown.conversion.result === null) problems.push(`${what}: no conversion from the kept rates (${JSON.stringify(framesOf(run).at(-1)?.text)})`);
    else problems.push(...badNumbers(shown, [R]).map((p) => `${what}: ${p}`));
    // the hours since that fetch, or since the day the rates are dated
    const ages = [...agesFor(hours, hours + 12), ...agesFor(hours + window(ctx) / 3600, hours + 12 + window(ctx) / 3600)];
    if (shown.age === null || !ages.includes(shown.age)) problems.push(`${what}: the age reads ${shown.age ?? "none"}, want ${hours} h`);
  }
  const fresh = await visit("r2.json", 48);
  if (pushed(fresh.run, (e) => e.kind === "fetch", parseEffect) === 0) problems.push("opened two days later with a network: nothing was asked");
  if (fresh.shown.conversion === null || badNumbers(fresh.shown, [R2]).length > 0) problems.push(`opened two days later: the new rates are not shown (${JSON.stringify(framesOf(fresh.run).at(-1)?.text)})`);
  verdict(ctx, "8 opened again: the last rates and their age with no network, new ones when there is one", problems);
}

/** @param {Ctx} ctx */
export async function checks(ctx) {
  await checkWorld(ctx);
  await checkCanary(ctx);
  const rows = [DONE, ...many({ request: "fetch", outcome: "failed", why: "no network" }, 2), ...many({ ...DONE, body: "r2.json" }, 40)];
  const lines = [`wait for=${ctx.settle}`, ...hop(ctx, 25), ...hop(ctx, 50)];
  const opts = { files: BODIES, args: ["--now", iso(T0)] };
  await checkReplay(ctx, rows, lines, opts);
  await checkTrouble(ctx);
  await checkTwice(ctx, rows, lines, opts);
  await checkBadReplies(ctx);
  await checkAgain(ctx);
}

if (isMain(import.meta.url)) await main(checks);
