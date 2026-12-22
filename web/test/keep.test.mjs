// web/keep.js: where the page keeps a Program's `persist` values (bench/HOST.md `[host.store-places]`). A plain page has the
// browser's storage; a published artifact has its `db`, under the person's own path. A store that cannot be read is said
// so, never taken for empty, and writes are coalesced, one at a time per document.
import { test } from "node:test";
import assert from "node:assert/strict";
import { STORE_STATUS } from "../abi.js";
import { createKeeper, watchHiding } from "../keep.js";

const enc = (s) => new TextEncoder().encode(s);
const loaded = (r) => JSON.parse(new TextDecoder().decode(r.bytes));

function area() {
  const items = new Map();
  return {
    items,
    get length() { return items.size; },
    key: (i) => [...items.keys()][i] ?? null,
    getItem: (k) => items.get(k) ?? null,
    setItem: (k, v) => { items.set(k, String(v)); },
  };
}

const page = (a = area(), pathname = "/one.html") => ({ localStorage: a, location: { pathname } });

/** A clock and timers the test moves. */
function clock() {
  let now = 0;
  let timers = [];
  return {
    now: () => now,
    setTimer: (fn, ms) => { const t = { fn, at: now + ms }; timers.push(t); return t; },
    clearTimer: (t) => { timers = timers.filter((x) => x !== t); },
    async tick(ms) {
      const end = now + ms;
      for (;;) {
        timers.sort((a, b) => a.at - b.at);
        const t = timers[0];
        if (!t || t.at > end) break;
        timers.shift();
        now = t.at;
        t.fn();
        await new Promise((r) => setImmediate(r));
      }
      now = end;
      await new Promise((r) => setImmediate(r));
    },
  };
}

test("a plain page keeps each Program's document in the browser's storage and reads them back", async () => {
  const a = area();
  const k = createKeeper(page(a));
  assert.deepEqual(loaded(await k.load()), {});
  k.save("habits", enc('{"streak":3}'));
  k.save("counter", enc('{"n":1}'));
  const again = await createKeeper(page(a)).load();
  assert.equal(again.status, STORE_STATUS.FOUND);
  assert.deepEqual(loaded(again), { habits: { streak: 3 }, counter: { n: 1 } });
});

test("two pages on one origin keep apart", async () => {
  const a = area();
  createKeeper(page(a, "/one.html")).save("habits", enc('{"streak":3}'));
  assert.deepEqual(loaded(await createKeeper(page(a, "/two.html")).load()), {});
});

test("a storage that refuses, or a document that does not read, is refused and not taken for empty", async () => {
  const refused = [
    { get localStorage() { throw new Error("denied"); }, location: { pathname: "/" } },
    { location: { pathname: "/" } },
  ];
  const a = area();
  a.items.set("wb.persist:/:habits", "{not json");
  refused.push(page(a, "/"));
  for (const host of refused) assert.equal((await createKeeper(host).load()).status, STORE_STATUS.REFUSED);
});

/** A `claude` with `db` and `user`, over a map of documents. `failSet` is a code, an array of codes (one per set),
 *  or a `(docId, data) => code | null` that decides per set. */
function artifact({ docs = new Map(), id = "u1", fromCache = false, failSet = null, useNull = false, dbNull = false, userNull = false, reject = false } = {}) {
  const sets = [];
  const fails = [...(Array.isArray(failSet) ? failSet : [])];
  let held = 0;
  const gate = [];
  const col = (path) => ({
    get: async () => {
      const found = [...docs].filter(([k]) => k.startsWith(`${path}/`));
      return {
        empty: found.length === 0,
        metadata: { fromCache },
        docs: found.map(([k, v]) => ({ id: k.slice(path.length + 1), data: () => v })),
      };
    },
    doc: (docId) => ({
      set: (data) => {
        sets.push({ path: `${path}/${docId}`, data });
        held++;
        return new Promise((res, rej) => gate.push(() => {
          held--;
          const code = typeof failSet === "function" ? failSet(docId, data) : (Array.isArray(failSet) ? fails.shift() : failSet);
          if (code) return rej({ code });
          docs.set(`${path}/${docId}`, data);
          res();
        }));
      },
    }),
  });
  const claude = {
    use: async (name) => {
      if (useNull) return null;
      if (reject) throw new Error("refused");
      if (name === "db") return dbNull ? null : { collection: col };
      if (name === "user") return userNull ? null : { id: async () => id };
      return null;
    },
  };
  return { host: { claude, location: { pathname: "/" } }, docs, sets, release: async () => { gate.shift()?.(); await new Promise((r) => setImmediate(r)); }, held: () => held };
}

test("an artifact keeps under the person's own path and reads it back, wherever they open it", async () => {
  const w = artifact();
  const c = clock();
  const k = createKeeper(w.host, c);
  assert.deepEqual(loaded(await k.load()), {});
  k.save("habits", enc('{"streak":3}'));
  await c.tick(0);
  assert.equal(w.sets.length, 1);
  assert.equal(w.sets[0].path, "data/users/u1/persist:habits");
  await w.release();
  const again = await createKeeper(w.host, clock()).load();
  assert.deepEqual(loaded(again), { habits: { streak: 3 } });
});

test("a name the store's paths do not take is still its own document", async () => {
  const w = artifact();
  const c = clock();
  const k = createKeeper(w.host, c);
  await k.load();
  k.save("my day.bench", enc('{"a.n":1}'));
  await c.tick(0);
  assert.match(w.sets[0].path, /^data\/users\/u1\/persist:[A-Za-z0-9_.~:@+-]+$/);
  await w.release();
  assert.deepEqual(loaded(await createKeeper(w.host, clock()).load()), { "my day.bench": { "a.n": 1 } });
});

test("writes are coalesced: one in flight for a document, at most one a second, and the newest wins", async () => {
  const w = artifact();
  const c = clock();
  const k = createKeeper(w.host, c);
  await k.load();
  k.save("habits", enc('{"n":1}'));
  await c.tick(0);
  for (let n = 2; n <= 20; n++) k.save("habits", enc(`{"n":${n}}`));
  await c.tick(5000);
  assert.equal(w.sets.length, 1, "the first write has not come back");
  await w.release();
  await c.tick(5000);
  assert.equal(w.sets.length, 2);
  assert.equal(w.sets[1].data.v, '{"n":20}');
  await w.release();
  k.save("habits", enc('{"n":21}'));
  await c.tick(100);
  assert.equal(w.sets.length, 3, "a quiet document is written at once");
  await w.release();
  k.save("habits", enc('{"n":22}'));
  await c.tick(100);
  assert.equal(w.sets.length, 3, "not twice in a second");
  await c.tick(1000);
  assert.equal(w.sets.length, 4);
});

test("what is saved and not yet written is what a later load gives", async () => {
  const w = artifact();
  const k = createKeeper(w.host, clock());
  await k.load();
  k.save("habits", enc('{"n":9}'));
  assert.deepEqual(loaded(await k.load()), { habits: { n: 9 } }, "a replaced run worker asks again");
});

test("a read the store has not confirmed is refused, never an empty store", async () => {
  const w = artifact({ fromCache: true });
  assert.equal((await createKeeper(w.host, clock()).load()).status, STORE_STATUS.REFUSED);
});

test("a rejected call for a capability is refused, never an empty store", async () => {
  const w = artifact({ reject: true });
  assert.equal((await createKeeper(w.host, clock()).load()).status, STORE_STATUS.REFUSED);
});

test("an artifact with no store for this person keeps in the browser's own storage, as a plain page does", async () => {
  const TOLD = "Your values are kept in this browser only.";
  for (const options of [{ useNull: true }, { dbNull: true }, { userNull: true }, { id: null }]) {
    const a = area();
    const w = artifact(options);
    const host = { ...w.host, localStorage: a };
    const said = [];
    const options2 = { ...clock(), say: (m) => said.push(m) };
    const first = await createKeeper(host, options2).load();
    assert.equal(first.status, STORE_STATUS.FOUND, JSON.stringify(options));
    assert.deepEqual(loaded(first), {}, JSON.stringify(options));
    const k = createKeeper(host, options2);
    assert.equal((await k.load()).status, STORE_STATUS.FOUND, JSON.stringify(options));
    k.save("habits", enc('{"streak":3}'));
    const again = await createKeeper(host, clock()).load();
    assert.equal(again.status, STORE_STATUS.FOUND, JSON.stringify(options));
    assert.deepEqual(loaded(again), { habits: { streak: 3 } }, JSON.stringify(options));
    assert.deepEqual(said, [TOLD], JSON.stringify(options));
  }
});

test("an artifact with no store falls back to storage it cannot read by refusing, never an empty store", async () => {
  const hosts = [
    { claude: { use: async () => null }, location: { pathname: "/" } },
    { claude: { use: async () => null }, get localStorage() { throw new Error("denied"); }, location: { pathname: "/" } },
    (() => { const a = area(); a.items.set("wb.persist:/:habits", "{not json"); return { claude: { use: async () => null }, localStorage: a, location: { pathname: "/" } }; })(),
  ];
  for (const host of hosts) assert.equal((await createKeeper(host, clock()).load()).status, STORE_STATUS.REFUSED);
});

test("a fallback whose storage refuses a write says so and crashes nothing", async () => {
  const a = area();
  a.setItem = () => { throw new Error("quota"); };
  const host = { claude: { use: async () => null }, localStorage: a, location: { pathname: "/" } };
  const said = [];
  const k = createKeeper(host, { ...clock(), say: (m) => said.push(m) });
  assert.equal((await k.load()).status, STORE_STATUS.FOUND);
  k.save("habits", enc('{"n":1}'));
  k.save("counter", enc('{"n":2}'));
  // said per Program (leaf tvisif): each one's lost write is its own
  assert.deepEqual(said, [
    "Your values could not be kept (quota).",
    "Your values could not be kept (quota).",
  ]);
});

test("a lost write is remembered per Program and cleared by that Program's next successful write", async () => {
  const said = [];
  // habits fails, then succeeds, then fails again; counter fails and never succeeds
  let habits = 0;
  const w = artifact({
    failSet: (docId) => {
      if (docId === "persist:habits") return ++habits % 2 === 1 ? "quota_exceeded" : null;
      return "invalid_argument";
    },
  });
  const c = clock();
  const k = createKeeper(w.host, { ...c, say: (m) => said.push(m) });
  await k.load();
  const round = async (program, n) => { k.save(program, enc(`{"n":${n}}`)); await c.tick(2000); await w.release(); };
  await round("habits", 1); // lost, said
  await round("counter", 1); // lost, said: habits' loss does not hide it
  await round("habits", 2); // kept: clears habits
  await round("habits", 3); // lost again, said again
  await round("counter", 2); // lost again: counter never succeeded, still said
  assert.equal(said.length, 3, JSON.stringify(said));
  assert.match(said[0], /quota_exceeded/);
  assert.match(said[1], /invalid_argument/);
  assert.match(said[2], /quota_exceeded/);
});

test("a plain page's lost write is remembered per Program and cleared by the next good one", async () => {
  const a = area();
  const real = a.setItem.bind(a);
  let refusing = true;
  a.setItem = (key, v) => { if (refusing) throw new Error("quota"); real(key, v); };
  const said = [];
  const k = createKeeper(page(a), { say: (m) => said.push(m) });
  k.save("habits", enc('{"n":1}')); // lost, said
  refusing = false;
  k.save("habits", enc('{"n":2}')); // kept: clears habits
  refusing = true;
  k.save("habits", enc('{"n":3}')); // lost again, said again
  assert.equal(said.length, 2, JSON.stringify(said));
  assert.match(said[1], /quota/);
});

test("a use that never answers is refused after ten seconds", async () => {
  const c = clock();
  const k = createKeeper({ claude: { use: () => new Promise(() => {}) }, location: { pathname: "/" } }, c);
  const reading = k.load();
  await c.tick(10_000);
  assert.equal((await reading).status, STORE_STATUS.REFUSED);
});

test("a null for the store that arrives after the ten seconds keeps nothing either", async () => {
  const a = area();
  /** @type {(v: unknown) => void} */
  let resolveUse = () => {};
  const host = { claude: { use: () => new Promise((r) => { resolveUse = r; }) }, localStorage: a, location: { pathname: "/" } };
  const c = clock();
  const k = createKeeper(host, c);
  const reading = k.load();
  await c.tick(10_000);
  assert.equal((await reading).status, STORE_STATUS.REFUSED);
  resolveUse(null);
  await new Promise((r) => setImmediate(r));
  k.save("habits", enc('{"n":1}'));
  await c.tick(1000);
  assert.equal(a.items.size, 0, "a late null does not start keeping after the visit went on");
});

test("a write the store refuses is said once", async () => {
  const said = [];
  const w = artifact({ failSet: "invalid_argument" });
  const c = clock();
  const k = createKeeper(w.host, { ...c, say: (m) => said.push(m) });
  await k.load();
  for (let n = 0; n < 3; n++) {
    k.save("habits", enc(`{"n":${n}}`));
    await c.tick(2000);
    await w.release();
  }
  assert.equal(said.length, 1);
  assert.match(said[0], /invalid_argument/);
});

test("a write the store was not there for is tried once more, and the text is kept until written", async () => {
  const said = [];
  const w = artifact({ failSet: ["unavailable"] });
  const c = clock();
  const k = createKeeper(w.host, { ...c, say: (m) => said.push(m) });
  await k.load();
  k.save("habits", enc('{"n":1}'));
  await c.tick(0);
  await w.release();
  await c.tick(1000);
  assert.equal(w.sets.length, 2, "tried again, a second later");
  assert.equal(w.sets[1].data.v, '{"n":1}');
  await w.release();
  await c.tick(5000);
  assert.equal(w.sets.length, 2);
  assert.deepEqual(said, [], "nothing was lost, so nothing is said");
});

test("a write that fails twice is said, tried no more, and still waits for the page to be hidden", async () => {
  const said = [];
  const w = artifact({ failSet: ["unavailable", "unavailable"] });
  const c = clock();
  const k = createKeeper(w.host, { ...c, say: (m) => said.push(m) });
  await k.load();
  k.save("habits", enc('{"n":1}'));
  await c.tick(0);
  await w.release();
  await c.tick(1000);
  await w.release();
  await c.tick(60_000);
  assert.equal(w.sets.length, 2);
  assert.equal(said.length, 1);
  assert.match(said[0], /unavailable/);
  k.flush();
  await c.tick(0);
  assert.equal(w.sets.length, 3);
  assert.equal(w.sets[2].data.v, '{"n":1}');
});

test("a value saved after a write gave up is tried once more too", async () => {
  const w = artifact({ failSet: ["unavailable", "unavailable", "unavailable"] });
  const c = clock();
  const k = createKeeper(w.host, c);
  await k.load();
  k.save("habits", enc('{"n":1}'));
  await c.tick(0);
  await w.release();
  await c.tick(1000);
  await w.release();
  await c.tick(1000);
  k.save("habits", enc('{"n":2}'));
  await c.tick(1000);
  await w.release();
  await c.tick(1000);
  assert.equal(w.sets.length, 4, "tried again");
  assert.equal(w.sets[3].data.v, '{"n":2}');
});

test("a newer value gets its own try after a write gave up, and replaces what failed", async () => {
  const w = artifact({ failSet: ["unavailable", "unavailable"] });
  const c = clock();
  const k = createKeeper(w.host, c);
  await k.load();
  k.save("habits", enc('{"n":1}'));
  await c.tick(0);
  await w.release();
  await c.tick(1000);
  await w.release();
  await c.tick(1000);
  k.save("habits", enc('{"n":2}'));
  await c.tick(1000);
  assert.equal(w.sets.length, 3);
  assert.equal(w.sets[2].data.v, '{"n":2}');
});

test("a write the store will never take is not tried again", async () => {
  const w = artifact({ failSet: ["invalid_argument"] });
  const c = clock();
  const k = createKeeper(w.host, c);
  await k.load();
  k.save("habits", enc('{"n":1}'));
  await c.tick(0);
  await w.release();
  await c.tick(60_000);
  assert.equal(w.sets.length, 1);
});

test("a flush writes what waits at once, inside the second and while a write is out", async () => {
  const w = artifact();
  const c = clock();
  const k = createKeeper(w.host, c);
  await k.load();
  k.flush();
  await c.tick(0);
  assert.equal(w.sets.length, 0, "nothing waits");
  k.save("habits", enc('{"n":1}'));
  await c.tick(0);
  k.save("habits", enc('{"n":2}'));
  k.flush();
  await c.tick(0);
  assert.equal(w.sets.length, 2);
  assert.equal(w.sets[1].data.v, '{"n":2}');
  await w.release();
  await w.release();
  await c.tick(5000);
  assert.equal(w.sets.length, 2, "and it is not written again");
});

test("a page that is hidden or left flushes, asks the run for what it has not said, and flushes that", async () => {
  const doc = Object.assign(new EventTarget(), { visibilityState: "visible" });
  const win = new EventTarget();
  const calls = [];
  watchHiding(doc, win, { flush: () => calls.push("flush") }, async () => { calls.push("ask"); });
  const settle = () => new Promise((r) => setImmediate(r));
  doc.dispatchEvent(new Event("visibilitychange"));
  await settle();
  assert.deepEqual(calls, [], "shown again is not hidden");
  doc.visibilityState = "hidden";
  doc.dispatchEvent(new Event("visibilitychange"));
  assert.deepEqual(calls, ["flush", "ask"], "what waits goes before the run answers");
  await settle();
  assert.deepEqual(calls, ["flush", "ask", "flush"]);
  calls.length = 0;
  win.dispatchEvent(new Event("pagehide"));
  await settle();
  assert.deepEqual(calls, ["flush", "ask", "flush"]);
});

test("a run that cannot be asked leaves the flush standing", async () => {
  const doc = Object.assign(new EventTarget(), { visibilityState: "hidden" });
  const calls = [];
  watchHiding(doc, new EventTarget(), { flush: () => calls.push("flush") }, async () => { throw new Error("no run"); });
  doc.dispatchEvent(new Event("visibilitychange"));
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(calls, ["flush"]);
});

/** What a confirmed save resolved to so far; `null` while it has not. @param {Promise<string> | void} saving */
function heard(saving) {
  const got = { why: /** @type {string | null} */ (null) };
  void Promise.resolve(saving).then((why) => { got.why = why; });
  return got;
}

test("a save that asks to be confirmed answers only once the artifact's store has it", async () => {
  const w = artifact();
  const c = clock();
  const k = createKeeper(w.host, c);
  await k.load();
  const got = heard(k.save("habits", enc('{"n":1}'), true));
  await c.tick(0);
  assert.equal(got.why, null, "the write is out");
  await w.release();
  await c.tick(0);
  assert.equal(got.why, "");
});

test("a confirmed save is told why the store did not take it, and never waits for ever", async () => {
  const failing = artifact({ failSet: "quota_exceeded" });
  const c = clock();
  const k = createKeeper(failing.host, c);
  await k.load();
  const got = heard(k.save("habits", enc('{"n":1}'), true));
  await c.tick(0);
  await failing.release();
  await c.tick(0);
  assert.equal(got.why, "quota_exceeded");
  const silent = artifact();
  const d = clock();
  const j = createKeeper(silent.host, d);
  await j.load();
  const late = heard(j.save("habits", enc('{"n":1}'), true));
  await d.tick(60_000);
  assert.equal(late.why, "the store did not answer");
});

test("a confirmed save in the browser's storage is answered at once, and a store never read refuses", async () => {
  const c = clock();
  assert.equal(await createKeeper(page(), c).save("habits", enc("{}"), true), "");
  const a = area();
  a.setItem = () => { throw new Error("quota"); };
  assert.equal(await createKeeper(page(a), c).save("habits", enc("{}"), true), "quota");
  const unread = createKeeper(artifact({ reject: true }).host, c);
  await unread.load();
  assert.equal(await unread.save("habits", enc("{}"), true), "the store could not be read");
});
