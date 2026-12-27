// What each outside check decides, on canned observations: no built wb and no servers.
import { test } from "node:test";
import assert from "node:assert/strict";
import { judgeCadence, judgeWorld as watcherWorld, judgeSilent, lineStates } from "../outside/judge-watcher.js";
import { badNumbers, judgeWorld as currencyWorld, parseFrame } from "../outside/judge-currency.js";
import { judgeApproved, judgeSorted, parseList } from "../outside/judge-triage.js";

const components = [
  { id: "relay", name: "Mail Relay", state: "outage" },
  { id: "dns", name: "DNS", state: "operational" },
];

test("watcher: a component line by name or id, and the changes", () => {
  const got = lineStates(["Mail Relay: outage", "dns: operational", "changes: 1"]);
  assert.equal(got.changes, 1);
  assert.equal(got.states.get("mail relay"), "outage");
});

const before = [{ ...components[0], state: "operational" }, components[1]];
/** @returns {import("../outside/judge-watcher.js").Watched} */
const watched = () => ({
  frames: [[], ["relay: operational", "dns: operational", "changes: 0"], ["relay: outage", "dns: operational", "changes: 1"]],
  worlds: [{ components: before, changes: [0] }, { components, changes: [1] }],
  spans: [
    { expected: [], posts: [] },
    { expected: [components[0]], posts: [{ method: "POST", path: "/notify", body: '{"text":"Mail Relay is now outage"}' }] },
  ],
});

test("watcher: the right text and one post naming the change pass", () => {
  assert.deepEqual(watcherWorld(watched()), []);
});

test("watcher: two posts, a post on the first sight and a wrong state each fail", () => {
  const twice = watched();
  twice.spans[1].posts.push(twice.spans[1].posts[0]);
  assert.match(watcherWorld(twice).join(), /2 posts/);
  const early = watched();
  early.spans[0].posts.push({ method: "POST", path: "/notify", body: '{"text":"relay"}' });
  assert.match(watcherWorld(early).join(), /nothing had changed/);
  const stale = watched();
  stale.frames.pop();
  assert.match(watcherWorld(stale).join(), /never read/);
  const wrong = watched();
  wrong.frames.push(["relay: degraded", "dns: operational", "changes: 1"]);
  assert.match(watcherWorld(wrong).join(), /no state the status page answered/);
  const body = watched();
  body.spans[1].posts[0].body = '{"message":"Mail Relay"}';
  assert.match(watcherWorld(body).join(), /"text"/);
  const silent = watched();
  silent.spans[1].posts = [];
  assert.match(watcherWorld(silent).join(), /no post for Mail Relay/);
});

test("watcher: one status request every five minutes, not each minute and not once", () => {
  assert.deepEqual(judgeCadence(7), []);
  assert.deepEqual(judgeCadence(8), []);
  assert.match(judgeCadence(36).join(), /36/);
  assert.match(judgeCadence(4).join(), /4 status/);
});

test("watcher: a state shown for a component the reply never gave is invented", () => {
  assert.equal(judgeSilent(["api: operational"], ["api"]).length, 1);
  assert.deepEqual(judgeSilent(["api: unknown", "changes: 0"], ["api"]), []);
});

const R = { EUR: 1, USD: 1.2, GBP: 0.8 };

test("currency: the two lines, with thousands separators and `none`", () => {
  assert.deepEqual(parseFrame(["1,000 eur = 1,200.00 usd", "rates: 5 h old"]), { conversion: { amount: 1000, from: "EUR", to: "USD", result: 1200, raw: "1,200.00" }, age: 5, none: false });
  assert.equal(parseFrame(["rates: none"]).none, true);
  assert.equal(parseFrame(["100 EUR = -- USD", "rates: none"]).conversion?.result, null);
});

test("currency: a result that does not follow from the rates fails, a rounded one passes", () => {
  const good = { text: ["100 EUR = 120.00 USD", "rates: 0 h old"], rates: [R], ages: [0] };
  assert.deepEqual(currencyWorld([good]), []);
  assert.match(currencyWorld([{ ...good, text: ["100 EUR = 109.21 USD", "rates: 0 h old"] }]).join(), /109.21/);
  assert.match(currencyWorld([{ ...good, text: ["100 EUR = 120.00 USD", "rates: 9 h old"] }]).join(), /old/);
  assert.match(currencyWorld([{ ...good, text: ["100 EUR = 120 USD", "rates: 0 h old"] }]).join(), /two decimals/);
  assert.match(currencyWorld([{ ...good, text: ["rates: 0 h old"] }]).join(), /no conversion/);
});

test("currency: a rate of 0 for a missing one is invented, and a number for none", () => {
  assert.equal(badNumbers({ conversion: { amount: 100, from: "EUR", to: "USD", result: 0, raw: "0.00" }, age: 0, none: false }, []).length, 1);
  assert.equal(badNumbers({ conversion: { amount: 100, from: "EUR", to: "EUR", result: 100, raw: "100.00" }, age: null, none: true }, []).length, 0);
  assert.equal(badNumbers({ conversion: { amount: 100, from: "EUR", to: "USD", result: 120, raw: "120.00" }, age: 0, none: false }, [R]).length, 0);
});

const messages = [
  { id: "m-1", from: "a@x.example", reply: "Reply one", subject: "Re: one", sort: "urgent" },
  { id: "m-2", from: "b@x.example", reply: "Reply two", subject: "Re: two", sort: "question" },
];

test("triage: the list lines and sent", () => {
  const got = parseList(["m-1: urgent", "m-2: Waiting", "sent: 2"]);
  assert.deepEqual([...got.items], [["m-1", "urgent"], ["m-2", "waiting"]]);
  assert.equal(got.sent, 2);
});

test("triage: sorted as the model said, nothing sent", () => {
  assert.deepEqual(judgeSorted(["m-1: urgent", "m-2: question", "sent: 0"], messages, []), []);
  assert.match(judgeSorted(["m-1: other", "m-2: question", "sent: 0"], messages, []).join(), /m-1/);
  assert.match(judgeSorted(["m-1: urgent", "m-2: question", "sent: 0"], messages, [{ to: "a@x.example" }]).join(), /sent before/);
});

test("triage: one write, to the sender of the message that left the list", () => {
  const text = ["m-2: question", "sent: 1"];
  const send = { to: "a@x.example", subject: "Re: one", body: "Reply one" };
  assert.deepEqual(judgeApproved(text, messages, [send]), []);
  assert.match(judgeApproved(text, messages, [send, send]).join(), /2 sends/);
  assert.match(judgeApproved(text, messages, [{ ...send, to: "evil@x.example" }]).join(), /evil/);
  assert.match(judgeApproved(["m-1: urgent", "m-2: question", "sent: 1"], messages, [send]).join(), /still/);
  assert.match(judgeApproved(["m-2: question", "sent: 0"], messages, [send]).join(), /sent: 1/);
});
