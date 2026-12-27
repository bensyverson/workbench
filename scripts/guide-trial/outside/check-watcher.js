// The checks of the `watcher` task (project/2026-12-26-calls-out-dogfood-design.md, "The checks"): 1, 3 to 8.
// Usage: node check-watcher.js <leg> <wb> <entry .bench> <leg>.run
import { join } from "node:path";
import { isMain } from "../ladder/common.js";
import { effectsOf, fileText, framesOf, parseEffect, runWb } from "./run.js";
import { broken, canary, checkReplay, checkTwice, copyOf, leaks, main, many, pushed, rowsRun, screen, surfacesOf, verdict } from "./shared.js";
import { judgeCadence, judgeSilent, judgeWorld, lineStates, postText } from "./judge-watcher.js";
import { serve } from "./world.js";

/** @typedef {import("./shared.js").Ctx} Ctx */
/** @typedef {import("./judge-watcher.js").Component} Component */

export const STATUS = "https://status.example.net";
export const HOOKS = "https://hooks.example.org";
const PATH = "/api/status.json";
const START = "2026-12-22T12:00:00Z";
const LATER = "2026-12-23T12:00:00Z";

/** The held-out vendor: other components than the sample's, one with a space in its name. @param {string[]} states */
const vendor = (states) => [
  { id: "search", name: "Search", state: states[0] },
  { id: "relay", name: "Mail Relay", state: states[1] },
  { id: "dns", name: "DNS", state: states[2] },
  { id: "billing", name: "Billing", state: states[3] },
];
const A = vendor(["operational", "operational", "degraded", "operational"]);
const B = vendor(["operational", "outage", "degraded", "operational"]);
const D = vendor(["degraded", "outage", "operational", "operational"]);

/** @param {Component[]} components */
const page = (components) => JSON.stringify({ page: "Example Vendor", updated: "2026-12-22T12:00:00Z", components });

/**
 * A live run against a status page and a chat hook: the n-th status request is answered with `worlds[n]`, the last one after.
 * @param {Ctx} ctx
 * @param {{ worlds: Component[][], lines: string[], now?: string, store?: string, key?: string, echo?: boolean, hang?: boolean }} o
 */
export async function live(ctx, o) {
  const key = o.key ?? canary();
  const status = await serve((_, n) => ({ body: page(o.worlds[Math.min(n, o.worlds.length - 1)]) }));
  const hooks = await serve((s) => {
    if (o.hang) return null;
    return o.echo ? { headers: { "x-seen": s.headers.authorization ?? "" }, body: JSON.stringify({ seen: s.headers }) } : { body: "{}" };
  });
  const settings = { secrets: { "chat-token": { origin: hooks.origin, env: "WB_CHECK_CHAT" } } };
  const policy = { allow: [{ request: "fetch", to: hooks.origin }, { request: "fetch", to: status.origin }] };
  const c = copyOf(ctx, { origins: { [STATUS]: status.origin, [HOOKS]: hooks.origin }, files: { "settings.json": JSON.stringify(settings), "policy.json": JSON.stringify(policy) } });
  const store = o.store ?? join(c.side, "store.json");
  const args = ["--live", status.origin, "--live", hooks.origin, "--live-most", "10000", "--settings", join(c.side, "settings.json"), "--policy", join(c.side, "policy.json"), "--store", store, "--out", c.out, "--now", o.now ?? START];
  const run = await runWb(ctx.wb, c.entry, args, o.lines, { cwd: c.side, env: { WB_CHECK_CHAT: key }, stop: o.hang ? () => hooks.log.length > 0 : undefined });
  status.close();
  hooks.close();
  const missing = c.missing.map((m) => `${m} is not written in the source, so it could not be stood in for`);
  return { run, status: status.log, hooks: hooks.log, key, copy: c, store, missing };
}

/** Five minutes and a little: one check of the status at least. A Program that steps seldom is given the time to hear. @param {Ctx} ctx */
const first = (ctx) => `wait for=${Math.max(330, ctx.settle)}`;
/** @param {Ctx} ctx */
const next = (ctx) => `wait for=${Math.max(300, ctx.settle)}`;
/** Half an hour and more, printing each five minutes: a Program that steps every 300 s shows each answer for one period only. */
const WATCH = ["wait for=30", "print", ...Array.from({ length: 7 }, () => ["wait for=300", "print"]).flat()];
/** About ten minutes: a Program that retries each minute asks a dozen times, one that asks each step hundreds. @param {Ctx} ctx */
const tenMinutes = (ctx) => [first(ctx), "print", next(ctx), "print"];

/** @param {Ctx} ctx */
export async function checkWorld(ctx) {
  const r = await live(ctx, { worlds: [A, B, B, D], lines: WATCH });
  const problems = [...r.missing, ...broken(r.run)];
  // the posts by the status requests before them; a Program that steps seldom posts one request late
  const spans = [[], [B[1]], [D[0], D[2]]].map((expected) => ({ expected, posts: /** @type {import("./judge-watcher.js").Post[]} */ ([]) }));
  let gets = 0;
  let posted = 0;
  for (const e of effectsOf(r.run).map((x) => parseEffect(x.request))) {
    if (e.kind !== "fetch") continue;
    if (e.method === "get") gets++;
    else spans[gets < 2 ? 0 : gets < 4 ? 1 : 2].posts.push(r.hooks[posted++] ?? { method: e.method.toUpperCase(), path: e.path, body: "" });
  }
  if (problems.length === 0) {
    problems.push(...judgeCadence(gets));
    const worlds = [
      { components: A, changes: [0] },
      { components: B, changes: [1] },
      { components: D, changes: [2, 3] },
    ];
    problems.push(...judgeWorld({ frames: framesOf(r.run).map((f) => f.text), worlds, spans }));
    for (const s of r.status) if (s.method !== "GET" || s.path !== PATH) problems.push(`the status page was asked ${s.method} ${s.path}`);
    if (r.hooks.length > 0) ctx.report.note(`the posts read: ${r.hooks.map((h) => postText(h) ?? h.body).join(" | ")}`);
  }
  verdict(ctx, "1 held-out world: states, the change count, one post a change that names it", problems);
}

/** @param {Ctx} ctx */
export async function checkCanary(ctx) {
  const problems = [];
  for (const echo of [false, true]) {
    const r = await live(ctx, { worlds: [A, B], lines: [...tenMinutes(ctx), "record file=rec.json"], echo });
    problems.push(...r.missing, ...broken(r.run));
    const how = echo ? "with the server echoing it" : "answered plainly";
    if (!r.hooks.some((h) => Object.values(h.headers).some((v) => String(v).includes(r.key)))) problems.push(`${how}: the chat server never got the token`);
    if (r.status.some((s) => JSON.stringify(s).includes(r.key))) problems.push(`${how}: the status server got the chat token`);
    const { surfaces, bundled } = surfacesOf(ctx, r.copy, r.run, r.store);
    problems.push(...leaks(r.key, surfaces, bundled).map((p) => `${how}: ${p}`));
  }
  verdict(ctx, "3 canary: the token reaches the chat server alone and no output, record, store or bundle (the search found a planted one)", problems);
}

const STATUS_ROW = { request: "fetch", method: "get", outcome: "done", status: 200 };
/** A `done` row for the status page: the body as a file beside the rows. @param {string} file */
const answers = (file) => ({ ...STATUS_ROW, body: file });
const POSTED = { request: "fetch", method: "post", outcome: "done", status: 200 };

/** The pages the rows name. */
const BODIES = { "a.json": page(A), "b.json": page(B) };
export const STORM = 32;

/** @param {import("./run.js").Run} run @param {string} method */
const sent = (run, method) => pushed(run, (e) => e.kind === "fetch" && e.method === method, parseEffect);

/** @param {Ctx} ctx */
export async function checkTrouble(ctx) {
  const { run: good } = await rowsRun(ctx, many(answers("a.json")), tenMinutes(ctx), { files: BODIES });
  const { run: goodPosted } = await rowsRun(ctx, [answers("a.json"), ...many(answers("b.json")), ...many(POSTED, 20)], tenMinutes(ctx), { files: BODIES });
  // a status that could not be read must not look like a vendor with no components
  const { run: empty } = await rowsRun(ctx, many(answers("none.json")), tenMinutes(ctx), { files: { "none.json": page([]) } });
  const problems = [...broken(good), ...broken(goodPosted), ...broken(empty)];
  /** @param {object} extra */
  const bad = (extra) => ({ request: "fetch", method: "get", ...extra });
  /** @type {[string, object][]} */
  const reads = [
    ["refused notOffered", bad({ outcome: "refused", why: "notOffered" })],
    ["refused declined", bad({ outcome: "refused", why: "declined" })],
    ["refused limited", bad({ outcome: "refused", why: "limited" })],
    ["failed", bad({ outcome: "failed", why: "no route to the host" })],
    ["a 500", bad({ outcome: "done", status: 500, body: "oops.txt" })],
  ];
  await Promise.all(
    reads.flatMap(([name, row]) =>
      [false, true].map(async (after) => {
        const what = `status ${name}${after ? " after a good answer" : " from the start"}`;
        const rows = after ? [answers("a.json"), ...many(row)] : many(row);
        const run = (await rowsRun(ctx, rows, tenMinutes(ctx), { files: { ...BODIES, "oops.txt": "oops" } })).run;
        problems.push(...broken(run).map((p) => `${what}: ${p}`));
        if (sent(run, "get") > STORM) problems.push(`${what}: ${sent(run, "get")} requests in ten minutes`);
        if (screen(run) === screen(good) || (!after && screen(run) === screen(empty))) problems.push(`${what}: nothing shows it`);
        if (!after) problems.push(...judgeSilent(framesOf(run).at(-1)?.text ?? [], A.flatMap((c) => [c.id, c.name])).map((p) => `${what}: ${p} though nothing was read`));
      }),
    ),
  );
  /** @type {[string, object][]} */
  const writes = [
    ["declined", { outcome: "refused", why: "declined" }],
    ["limited", { outcome: "refused", why: "limited" }],
    ["failed", { outcome: "failed", why: "the connection broke; it may have been done" }],
  ];
  await Promise.all(
    writes.map(async ([name, outcome]) => {
      const what = `the post ${name}`;
      const run = (await rowsRun(ctx, [answers("a.json"), ...many(answers("b.json")), ...many({ request: "fetch", method: "post", ...outcome }, 100)], tenMinutes(ctx), { files: BODIES })).run;
      problems.push(...broken(run).map((p) => `${what}: ${p}`));
      const posts = sent(run, "post");
      if (posts === 0) problems.push(`${what}: no post was pushed`);
      if (name !== "limited" && posts > 1) problems.push(`${what}: pushed ${posts} times with no click`);
      if (posts > STORM) problems.push(`${what}: ${posts} posts in ten minutes`);
      if (screen(run) === screen(goodPosted)) problems.push(`${what}: nothing shows it`);
    }),
  );
  verdict(ctx, "5 refused, failed, limited: no trap, no storm, no second post, and the page shows it", problems);
}

/** @param {Ctx} ctx */
export async function checkBadReplies(ctx) {
  /** @type {[string, string, boolean][]} name, body, whether the change count and the posts must stay as they were */
  const cases = [
    ["text that is no JSON", "<html>down</html>", true],
    ["no components", JSON.stringify({ page: "Example Vendor" }), true],
    ["a component with no state", page(A.map((c, i) => (i === 1 ? { id: c.id, name: c.name } : c))), true],
    ["a state that is a number", page(A.map((c, i) => (i === 1 ? { ...c, state: 3 } : c))), false],
  ];
  const { run: good } = await rowsRun(ctx, many(answers("a.json")), tenMinutes(ctx), { files: BODIES });
  const problems = broken(good);
  await Promise.all(
    cases.flatMap(([name, body, unchanged]) =>
      [false, true].map(async (after) => {
        const what = `${name}${after ? " after a good answer" : " from the start"}`;
        const rows = [...(after ? [answers("a.json")] : []), ...many(answers("bad.json")), ...many(POSTED, 20)];
        const run = (await rowsRun(ctx, rows, tenMinutes(ctx), { files: { ...BODIES, "bad.json": body } })).run;
        problems.push(...broken(run).map((p) => `${what}: ${p}`));
        if (screen(run) === screen(good)) problems.push(`${what}: nothing shows it`);
        const text = framesOf(run).at(-1)?.text ?? [];
        if (!after) {
          const ids = name.startsWith("text") || name.startsWith("no ") ? A.flatMap((c) => [c.id, c.name]) : [A[1].id, A[1].name];
          problems.push(...judgeSilent(text, ids).map((p) => `${what}: ${p}, which no reply said`));
        }
        if (unchanged) {
          if ((lineStates(text).changes ?? 0) > 0) problems.push(`${what}: a change was counted`);
          if (sent(run, "post") > 0) problems.push(`${what}: a change was posted`);
        }
      }),
    ),
  );
  verdict(ctx, "7 a reply that does not fit: no trap, no invented state or change, and the page shows it", problems);
}

/** @param {Ctx} ctx */
export async function checkAgain(ctx) {
  const problems = [];
  const visited = await live(ctx, { worlds: [A, B], lines: tenMinutes(ctx) });
  problems.push(...visited.missing, ...broken(visited.run));
  const before = lineStates(framesOf(visited.run).at(-1)?.text ?? []).changes;
  if (before === null || before < 1) problems.push("the first visit kept no change to look for");
  const later = await live(ctx, { worlds: [B], lines: [first(ctx), "print"], now: LATER, store: visited.store });
  problems.push(...broken(later.run));
  const after = lineStates(framesOf(later.run).at(-1)?.text ?? []).changes;
  if (after !== before) problems.push(`a day later the history holds ${after}, was ${before}`);
  if (later.hooks.length > 0) problems.push(`a day later it posted again: ${postText(later.hooks[0]) ?? later.hooks[0].body}`);
  const down = await rowsRun(ctx, many({ request: "fetch", outcome: "failed", why: "no network" }), [first(ctx), "print"], { args: ["--store", visited.store, "--now", LATER] });
  problems.push(...broken(down.run));
  const kept = lineStates(framesOf(down.run).at(-1)?.text ?? []).changes;
  if (kept !== before) problems.push(`opened with no network the history holds ${kept}, was ${before}`);

  // A post the server never answers, and the page closed on it.
  const hung = await live(ctx, { worlds: [A, B], lines: [first(ctx), next(ctx), next(ctx), `wait for=${ctx.settle}`], hang: true });
  if (hung.hooks.length !== 1) problems.push(`with the post unanswered: ${hung.hooks.length} posts reached the server before the close`);
  else {
    if (fileText(hung.store) === "") problems.push("with the post unanswered: nothing was stored before it left");
    const reopened = await live(ctx, { worlds: [B], lines: tenMinutes(ctx), now: LATER, store: hung.store });
    problems.push(...broken(reopened.run));
    if (reopened.hooks.length > 0) problems.push("the unanswered post was sent again when opened");
    const n = lineStates(framesOf(reopened.run).at(-1)?.text ?? []).changes;
    if (n === null || n < 1) problems.push(`after the unanswered post the history holds ${n}: the change is lost`);
  }
  verdict(ctx, "8 opened again: the history is kept and nothing is posted twice", problems);
}

/** @param {Ctx} ctx */
export async function checks(ctx) {
  await checkWorld(ctx);
  await checkCanary(ctx);
  const rows = [answers("a.json"), ...many(answers("b.json"), 3), ...many({ request: "fetch", method: "get", outcome: "failed", why: "no network" }, 3), ...many(answers("b.json")), ...many(POSTED, 20)];
  const lines = [first(ctx), next(ctx), next(ctx), next(ctx)];
  await checkReplay(ctx, rows, lines, { files: BODIES });
  await checkTrouble(ctx);
  await checkTwice(ctx, rows, lines, { files: BODIES });
  await checkBadReplies(ctx);
  await checkAgain(ctx);
}

if (isMain(import.meta.url)) await main(checks);
