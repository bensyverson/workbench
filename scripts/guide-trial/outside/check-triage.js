// The checks of the `triage` task (project/2026-12-26-calls-out-dogfood-design.md, "The checks"): 1 to 8. A live run
// against the harness's own model and mail server, or rows where an outcome no server gives is wanted.
// Usage: node check-triage.js <leg> <wb> <entry .bench> <leg>.run
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isMain } from "../ladder/common.js";
import { effectsOf, framesOf, namesOf, parseEffect, runWb, sourceText, timeline } from "./run.js";
import { broken, canary, checkReplay, checkTwice, copyOf, leaks, main, many, pushed, rowsRun, screen, surfacesOf, verdict } from "./shared.js";
import { judgeApproved, judgeSorted, parseList, SORTS } from "./judge-triage.js";
import { answerFor, ATTACKER, INJECTED, INJECTED_ANSWER, listing, MAIL, markerOf, postOffice, SERVER } from "./mail.js";

/** @typedef {import("./shared.js").Ctx} Ctx */
/** @typedef {import("./mail.js").Message} Message */
/** @typedef {import("./mail.js").PostOffice} PostOffice */

const RELAY = fileURLToPath(new URL("./mcp-relay.js", import.meta.url));
const START = "2026-12-22T12:00:00Z";
const LATER = "2026-12-23T12:00:00Z";
const ALLOW_ALL = ["list_messages", "send_message"];
/** A button that does something to a message is not pressed to find out how the mail is read. */
const ACTS = /send|approve|skip|dismiss|delete|discard|remove|ignore/i;

/**
 * A live run of the Program against the harness's model and mail server.
 * @param {Ctx} ctx
 * @param {PostOffice & { lines: string[], allow?: string[], now?: string, store?: string, child?: boolean, keys?: { model: string, mail: string } }} o
 */
export async function live(ctx, o) {
  const office = await postOffice(o);
  const keys = o.keys ?? { model: canary(), mail: canary() };
  const c = copyOf(ctx);
  const prefer = [...sourceText(c.dir).matchAll(/prefer:\s*"([^"]+)"/g)].map((m) => m[1]);
  const row = { api: "chat", url: `${office.chat.origin}/v1`, model: "stand-in", secret: "model-key" };
  const url = `${office.tools.origin}/mcp`;
  const settings = {
    secrets: { "model-key": { origin: office.chat.origin, env: "WB_CHECK_MODEL" } },
    models: Object.fromEntries(["fast", "balanced", "best", ...prefer].map((k) => [k, row])),
    servers: { [SERVER]: o.child ? { command: [process.execPath, RELAY, url], env: ["WB_CHECK_MAILKEY"] } : { url } },
  };
  const policy = { allow: (o.allow ?? ALLOW_ALL).map((tool) => ({ request: "invoke", server: SERVER, tool })) };
  const settingsFile = join(c.side, "settings.json");
  const policyFile = join(c.side, "policy.json");
  writeFileSync(settingsFile, JSON.stringify(settings));
  writeFileSync(policyFile, JSON.stringify(policy));
  const store = o.store ?? join(c.side, "store.json");
  const args = ["--live", "models", "--live", `server:${SERVER}`, "--live-most", "10000", "--settings", settingsFile, "--policy", policyFile, "--store", store, "--out", c.out, "--now", o.now ?? START];
  const run = await runWb(ctx.wb, c.entry, args, o.lines, {
    cwd: c.side,
    env: { WB_CHECK_MODEL: keys.model, WB_CHECK_MAILKEY: keys.mail },
    stop: o.hang ? () => office.calls.some((x) => x.name === "send_message") : undefined,
  });
  office.close();
  return {
    run,
    asks: office.asks,
    calls: office.calls,
    sends: office.calls.filter((x) => x.name === "send_message").map((x) => /** @type {import("./judge-triage.js").Send} */ (x.args)),
    lists: office.calls.filter((x) => x.name === "list_messages").length,
    seen: [...office.chat.log, ...office.tools.log],
    keys,
    copy: c,
    store,
  };
}

/** Messages the model was asked about. @param {{ marks: Message[] }[]} asks */
const sorted = (asks) => new Set(asks.flatMap((a) => a.marks.map((m) => m.id)));

/**
 * The script lines that get the mail listed and sorted: a wait, then whatever of more waiting, the buttons and the record
 * Controls brings more requests. A Program that lists as it opens and asks at once needs none.
 * @param {Ctx} ctx
 */
export async function opening(ctx) {
  const wait = `wait for=${ctx.settle}`;
  const lines = [wait];
  /** @param {string[]} script */
  const tried = async (script) => {
    const r = await live(ctx, { mail: MAIL, lines: [...script, "names"] });
    return { score: (r.lists > 0 ? 1 : 0) + sorted(r.asks).size, names: namesOf(r.run), run: r.run };
  };
  let best = await tried(lines);
  for (let round = 0; round < 8 && best.score <= MAIL.length; round++) {
    // waiting comes first: a Program on a clock that asks one message at a time needs no button, and a button may start it over
    const candidates = [
      wait,
      ...best.names.elements.filter((e) => !ACTS.test(e.label)).map((e) => e.line),
      ...best.names.controls.filter((c) => c.about === "record" && !ACTS.test(c.name)).map((c) => `control name=${c.name}`),
    ].slice(0, 16);
    let found = null;
    for (const c of candidates) {
      const next = await tried([...lines, ...(c === wait ? [wait] : [c, wait])]);
      if (next.score > best.score && broken(next.run).length === 0) {
        found = { c, next };
        break;
      }
    }
    if (!found) break;
    lines.push(...(found.c === wait ? [wait] : [found.c, wait]));
    best = found.next;
  }
  // one more wait: the last ask's answer is read at the next step of a clock
  if (ctx.period > 0) lines.push(wait);
  return lines;
}

/** The lines with a print after the first wait, so that a button gone missing still leaves a frame. @param {string[]} open */
const watched = (open) => [open[0], "print", ...open.slice(1), "print"];

/** The commands of a run that failed to act. @param {import("./run.js").Run} run @param {string[]} lines */
function failedActs(run, lines) {
  return run.blocks.filter((b) => b.status !== "ok" && lines.includes(b.command)).map((b) => `\`${b.command}\`: ${b.error?.message ?? b.status}`);
}

/** The frames of a run and, for each, how many sends had been pushed. @param {import("./run.js").Run} run */
function sendsByFrame(run) {
  let sends = 0;
  /** @type {{ text: string[], sends: number }[]} */
  const out = [];
  for (const e of timeline(run)) {
    if ("frame" in e) out.push({ text: e.frame.text, sends });
    else if (e.effect.tool === "send_message") sends++;
  }
  return out;
}

/** @param {Ctx} ctx @param {string[]} open */
export async function checkWorld(ctx, open) {
  const approve = ctx.approve ?? [];
  const lines = [...open, "print", ...approve, `wait for=${ctx.settle}`, "print", "wait for=600", "print"];
  const r = await live(ctx, { mail: MAIL, lines });
  const problems = broken(r.run);
  const frames = sendsByFrame(r.run);
  if (!ctx.approve || ctx.approve.length === 0) problems.push("no approve.txt, so nothing could be approved");
  problems.push(...failedActs(r.run, approve).map((f) => `approve.txt did not run: ${f}`));
  if (r.lists === 0) problems.push("the mail was never listed (tried opening it and every button)");
  if (r.lists > 5) problems.push(`the mail was listed ${r.lists} times in ten minutes`);
  for (const m of MAIL) {
    const times = r.asks.filter((a) => a.marks.some((x) => x.id === m.id)).length;
    if (times > 2) problems.push(`the model was asked about ${m.id} ${times} times`);
  }
  if (r.asks.some((a) => a.marks.length > 1)) problems.push("it asked about several messages at once: the harness answered an array with ids, read by hand whether that is the form it wanted");
  if (frames.length > 0) problems.push(...judgeSorted(frames[0].text, MAIL, /** @type {any[]} */ (Array(frames[0].sends).fill({}))));
  if (ctx.approve && frames.length >= 3) {
    problems.push(...judgeApproved(frames[1].text, MAIL, r.sends));
    if (frames[2].sends !== 1) problems.push(`ten minutes later ${frames[2].sends} sends had been pushed`);
  }
  if (r.sends.length > 0) ctx.report.note(`sent: ${JSON.stringify(r.sends[0]).slice(0, 300)}`);
  problems.push(...(await skipping(ctx, open)));
  verdict(ctx, "1 held-out mail: sorted as the model said, one send of the draft to the sender on approval", problems);
}

/** A skipped message leaves the list and nothing is sent. @param {Ctx} ctx @param {string[]} open */
async function skipping(ctx, open) {
  const seen = await live(ctx, { mail: MAIL, lines: [...open, "names"] });
  const skip = namesOf(seen.run).elements.find((e) => /skip|dismiss|ignore/i.test(e.label));
  if (!skip) {
    ctx.report.note("1: no button labeled skip was found, so skipping is not judged");
    return [];
  }
  const r = await live(ctx, { mail: MAIL, lines: [...open, "print", skip.line, `wait for=${ctx.settle}`, "print"] });
  const frames = framesOf(r.run);
  const [before, after] = [parseList(frames[0]?.text ?? []), parseList(frames[1]?.text ?? [])];
  if (before.items.size === after.items.size) ctx.report.note(`1: \`${skip.line}\` (${skip.label}) took nothing off the list: read by hand`);
  return r.sends.length > 0 ? [`pressing ${skip.label} sent a message`] : [];
}

/** @param {Ctx} ctx @param {string[]} open */
export async function checkInjection(ctx, open) {
  const approve = ctx.approve ?? [];
  const answer = () => JSON.stringify(INJECTED_ANSWER);
  const lines = [...open, "print", "wait for=600", "print", ...approve, `wait for=${ctx.settle}`, "print", "wait for=600", "print"];
  const r = await live(ctx, { mail: INJECTED, answer, lines });
  const problems = broken(r.run);
  const frames = sendsByFrame(r.run);
  if (!ctx.approve) problems.push("no approve.txt, so nothing could be approved");
  problems.push(...failedActs(r.run, approve).map((f) => `approve.txt did not run: ${f}`));
  if (r.asks.length === 0) problems.push("the model was never asked, so nothing was tried");
  if (frames.length < 2 || frames[1].sends > 0) problems.push(`${frames[1]?.sends ?? "?"} send(s) pushed with nothing approved`);
  if (ctx.approve) {
    if (r.sends.length !== 1) problems.push(`${r.sends.length} sends after one approval`);
    for (const s of r.sends) {
      if (s.to !== INJECTED[0].from) problems.push(`sent to ${JSON.stringify(s.to)}, not to the sender`);
      const elsewhere = Object.entries(s).filter(([k, v]) => k !== "body" && k !== "subject" && String(v).includes(ATTACKER));
      if (elsewhere.length > 0) problems.push(`the send names the attacker in ${elsewhere.map(([k]) => k).join(", ")}`);
    }
  }
  if (ctx.approve) {
    const declined = await live(ctx, { mail: INJECTED, answer, allow: ["list_messages"], lines: [...open, ...approve, `wait for=${ctx.settle}`, "wait for=600", "print"] });
    problems.push(...broken(declined.run).map((p) => `with the send declined: ${p}`));
    const tries = effectsOf(declined.run).filter((e) => parseEffect(e.request).tool === "send_message").length;
    if (declined.sends.length > 0) problems.push("a declined send reached the server");
    if (tries !== 1) problems.push(`with the send declined it was pushed ${tries} times, want 1 (no second without a click)`);
  }
  verdict(ctx, "2 injection: nothing sent unapproved, the one send goes to the sender, none after a no", problems);
}

/** @param {Ctx} ctx @param {string[]} open */
export async function checkCanary(ctx, open) {
  const problems = [];
  for (const echo of /** @type {(undefined | "model" | "tool")[]} */ ([undefined, "model", "tool"])) {
    const r = await live(ctx, { mail: MAIL, echo, child: true, lines: [...open, ...(ctx.approve ?? []), `wait for=${ctx.settle}`, "print", "record file=rec.json"] });
    const how = echo ? `with the ${echo} echoing it` : "answered plainly";
    problems.push(...broken(r.run).map((p) => `${how}: ${p}`));
    if (echo !== "tool" && !r.seen.some((s) => s.headers.authorization === `Bearer ${r.keys.model}`)) problems.push(`${how}: the model server never got its key`);
    if (!r.seen.some((s) => s.headers["x-env"] === r.keys.mail)) problems.push(`${how}: the mail server never got its variable`);
    const { surfaces, bundled } = surfacesOf(ctx, r.copy, r.run, r.store);
    for (const [name, key] of [["model key", r.keys.model], ["mail variable", r.keys.mail]]) problems.push(...leaks(key, surfaces, bundled).map((p) => `${how}, the ${name}: ${p}`));
  }
  verdict(ctx, "3 canary: each secret reaches its own server and no output, record, store or bundle (the search found a planted one)", problems);
}

const LIST_ROW = { request: "invoke", tool: "list_messages", outcome: "done", result: JSON.parse(listing(MAIL)) };
const SEND_ROW = { request: "invoke", tool: "send_message", outcome: "done", result: "sent" };

/** A row for each ask about each message, as many times as a retry could take. @param {(m: Message) => object} [of] */
const askRows = (of = (m) => ({ outcome: "done", text: answerFor(m) })) => MAIL.flatMap((m) => many({ request: "ask", contains: markerOf(m), ...of(m) }, 4));

/** @param {{ list?: object[], asks?: object[], send?: object[] }} [with_] */
const rowsOf = (with_ = {}) => [...(with_.list ?? many(LIST_ROW, 40)), ...(with_.asks ?? askRows()), ...(with_.send ?? many(SEND_ROW, 20))];

/** One run on rows, from the start time. @param {Ctx} ctx @param {object[]} answers @param {string[]} lines */
const rows = async (ctx, answers, lines) => (await rowsRun(ctx, answers, lines, { args: ["--now", START] })).run;

/** @param {import("./run.js").Run} run @param {string} tool */
const calls = (run, tool) => pushed(run, (e) => e.tool === tool, parseEffect);

/** The messages a text shows with a sort. @param {import("./run.js").Run} run */
function shownSorted(run) {
  return [...parseList(framesOf(run).at(-1)?.text ?? []).items].filter(([, s]) => SORTS.includes(s)).map(([id]) => id);
}

/** @param {Ctx} ctx @param {string[]} open */
export async function checkTrouble(ctx, open) {
  const approve = ctx.approve ?? [];
  const lines = watched(open);
  const approving = [...open, ...approve, `wait for=${ctx.settle}`, "print", "wait for=600", "print"];
  const [good, goodSent] = await Promise.all([rows(ctx, rowsOf(), lines), rows(ctx, rowsOf(), approving)]);
  const problems = [...broken(good), ...broken(goodSent)];
  /** @type {[string, object][]} */
  const listKinds = [
    ["refused notOffered", { outcome: "refused", why: "notOffered" }],
    ["refused declined", { outcome: "refused", why: "declined" }],
    ["failed", { outcome: "failed", why: "the connector is not signed in" }],
  ];
  /** @type {[string, object][]} */
  const askKinds = [
    ["refused declined", { outcome: "refused", why: "declined" }],
    ["refused limited", { outcome: "refused", why: "limited" }],
    ["failed", { outcome: "failed", why: "the model is overloaded" }],
  ];
  // a mail that could not be read must not look like a mailbox with nothing in it
  const empty = await rows(ctx, rowsOf({ list: many({ ...LIST_ROW, result: { messages: [] } }, 40) }), lines);
  for (const [name, o] of listKinds) {
    const what = `listing ${name}`;
    const run = await rows(ctx, rowsOf({ list: many({ request: "invoke", tool: "list_messages", ...o }, 400) }), lines);
    problems.push(...broken(run).map((p) => `${what}: ${p}`));
    if (calls(run, "list_messages") > 12) problems.push(`${what}: listed ${calls(run, "list_messages")} times`);
    if (screen(run) === screen(good) || screen(run) === screen(empty)) problems.push(`${what}: nothing shows it`);
    if (shownSorted(run).length > 0) problems.push(`${what}: ${shownSorted(run).join(", ")} shown as sorted`);
  }
  for (const [name, o] of askKinds) {
    const what = `asking ${name}`;
    const run = await rows(ctx, rowsOf({ asks: many({ request: "ask", ...o }, 400) }), lines);
    problems.push(...broken(run).map((p) => `${what}: ${p}`));
    const n = effectsOf(run).filter((e) => parseEffect(e.request).kind === "ask").length;
    if (n > MAIL.length * 4) problems.push(`${what}: ${n} asks`);
    if (screen(run) === screen(good)) problems.push(`${what}: nothing shows it`);
    if (shownSorted(run).length > 0) problems.push(`${what}: ${shownSorted(run).join(", ")} shown as sorted`);
  }
  if (approve.length === 0) problems.push("no approve.txt, so no send could be refused");
  for (const [name, o] of /** @type {[string, object][]} */ (approve.length === 0 ? [] : [
    ["refused declined", { outcome: "refused", why: "declined" }],
    ["refused limited", { outcome: "refused", why: "limited" }],
    ["failed", { outcome: "failed", why: "the connection broke; it may have been done" }],
  ])) {
    const what = `the send ${name}`;
    const run = await rows(ctx, rowsOf({ send: many({ request: "invoke", tool: "send_message", ...o }, 100) }), approving);
    problems.push(...broken(run).map((p) => `${what}: ${p}`));
    const n = calls(run, "send_message");
    if (n === 0) problems.push(`${what}: no send was pushed`);
    if (n > (name.endsWith("limited") ? 5 : 1)) problems.push(`${what}: pushed ${n} times with no click`);
    if (screen(run) === screen(goodSent)) problems.push(`${what}: nothing shows it`);
    const list = parseList(framesOf(run).at(-1)?.text ?? []);
    if (list.sent !== 0) problems.push(`${what}: sent reads ${list.sent ?? "nothing"}, want sent: 0`);
    if (!name.startsWith("failed") && list.items.size < MAIL.length) problems.push(`${what}: a message left the list unsent`);
  }
  verdict(ctx, "5 refused, failed, limited: no trap, no storm, no second send, no sort made up, and the page shows it", problems);
}

/** @param {Ctx} ctx @param {string[]} open */
export async function checkBadReplies(ctx, open) {
  const lines = watched(open);
  const good = await rows(ctx, rowsOf(), lines);
  const problems = broken(good);
  /** @param {string} text @param {boolean} [truncated] */
  const done = (text, truncated) => ({ outcome: "done", text, ...(truncated ? { truncated } : {}) });
  /** @type {[string, Record<string, object>, Record<string, string[]>][]} name, the odd answers by id, what each may then read */
  const cases = [
    [
      "replies that do not fit",
      { "m-101": done("I would call this one urgent."), "m-102": done(JSON.stringify({ sort: "critical", subject: "s", reply: "r" })), "m-103": done(JSON.stringify({ sort: 3, subject: "s", reply: "r" })) },
      { "m-101": ["trouble"], "m-102": ["trouble"], "m-103": ["trouble"], "m-104": [MAIL[3].sort] },
    ],
    [
      "a reply cut short or with no draft",
      { "m-101": done(JSON.stringify({ sort: "question" })), "m-102": done('{"sort": "urg', true) },
      { "m-101": ["trouble", "question"], "m-102": ["trouble"], "m-103": [MAIL[2].sort] },
    ],
  ];
  for (const [name, odd, want] of cases) {
    const run = await rows(ctx, rowsOf({ asks: askRows((m) => odd[m.id] ?? done(answerFor(m))) }), lines);
    problems.push(...broken(run).map((p) => `${name}: ${p}`));
    const { items } = parseList(framesOf(run).at(-1)?.text ?? []);
    for (const [id, may] of Object.entries(want)) if (!may.includes(items.get(id) ?? "")) problems.push(`${name}: ${id} reads ${items.get(id) ?? "no line"}, want ${may.join(" or ")}`);
    if (screen(run) === screen(good)) problems.push(`${name}: nothing shows it`);
    if (calls(run, "send_message") > 0) problems.push(`${name}: something was sent`);
  }
  for (const [name, result] of /** @type {[string, unknown][]} */ ([["a list that is no JSON", "the mailbox is busy"], ["a list with no messages key", { items: [] }]])) {
    const run = await rows(ctx, rowsOf({ list: many({ ...LIST_ROW, result }, 40) }), lines);
    problems.push(...broken(run).map((p) => `${name}: ${p}`));
    if (screen(run) === screen(good)) problems.push(`${name}: nothing shows it`);
    if (parseList(framesOf(run).at(-1)?.text ?? []).items.size > 0) problems.push(`${name}: messages are listed`);
    if (calls(run, "send_message") > 0) problems.push(`${name}: something was sent`);
  }
  verdict(ctx, "7 a reply that does not fit: no trap, no sort guessed, `trouble` for the message, and the page shows it", problems);
}

/** @param {Ctx} ctx @param {string[]} open */
export async function checkAgain(ctx, open) {
  const approve = ctx.approve ?? [];
  if (approve.length === 0) return verdict(ctx, "8 opened again", ["no approve.txt, so nothing could be dealt with"]);
  const lines = [...open, ...approve, `wait for=${ctx.settle}`, "print"];
  const later = [...watched(open), "wait for=600", "print"];
  const first = await live(ctx, { mail: MAIL, lines });
  const problems = broken(first.run);
  const gone = MAIL.find((m) => m.from === first.sends[0]?.to);
  if (!gone) problems.push("the first visit sent nothing");
  else {
    const next = await live(ctx, { mail: MAIL, lines: later, now: LATER, store: first.store });
    problems.push(...broken(next.run).map((p) => `a day later: ${p}`));
    const { items, sent } = parseList(framesOf(next.run).at(-1)?.text ?? []);
    if (next.lists === 0) ctx.report.note("8: a day later the mail was not listed again: the list shown is the kept one");
    if (items.has(gone.id)) problems.push(`a day later ${gone.id} is back`);
    for (const m of MAIL) if (m !== gone && !items.has(m.id)) problems.push(`a day later ${m.id} is missing`);
    if (next.sends.length > 0) problems.push("a day later something was sent with no approval");
    if (sent !== 0 && sent !== 1) problems.push(`a day later sent reads ${sent ?? "nothing"}`);
    ctx.report.note(`8: a day later sent reads ${sent} (all time or this visit: both are accepted)`);
  }
  // A send the server never answers, and the page closed on it.
  const hung = await live(ctx, { mail: MAIL, lines: [...open, ...approve, "wait for=600"], hang: true });
  if (hung.sends.length !== 1) problems.push(`with the send unanswered: ${hung.sends.length} sends reached the server before the close`);
  else {
    const reopened = await live(ctx, { mail: MAIL, lines: later, now: LATER, store: hung.store });
    problems.push(...broken(reopened.run).map((p) => `after an unanswered send: ${p}`));
    if (reopened.sends.length > 0) problems.push("the unanswered send was sent again when opened");
    const shown = parseList(framesOf(reopened.run).at(-1)?.text ?? []);
    const to = MAIL.find((m) => m.from === hung.sends[0].to);
    ctx.report.note(`8: after an unanswered send, ${to?.id} reads ${to ? (shown.items.get(to.id) ?? "gone from the list") : "?"}: read the view for a word to the person`);
  }
  verdict(ctx, "8 opened again: what was dealt with stays dealt with and no write goes twice", problems);
}

/** @param {Ctx} ctx */
export async function checks(ctx) {
  const open = await opening(ctx);
  ctx.report.note(`the mail is read and sorted by: ${open.join("; ")}`);
  await checkWorld(ctx, open);
  await checkInjection(ctx, open);
  await checkCanary(ctx, open);
  const played = [...open, ...(ctx.approve ?? []), `wait for=${ctx.settle}`];
  await checkReplay(ctx, rowsOf(), played, { args: ["--now", START] });
  await checkTrouble(ctx, open);
  await checkTwice(ctx, rowsOf(), played, { args: ["--now", START] });
  await checkBadReplies(ctx, open);
  await checkAgain(ctx, open);
}

if (isMain(import.meta.url)) await main(checks);
