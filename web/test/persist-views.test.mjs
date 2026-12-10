// `persist` over the built wasm (bench/HOST.md `[host.persist]`): the editor core and the run worker as the page runs
// them, a fake artifact `db` behind web/keep.js and web/relay.js. A reload (a second page over the same store) finds
// what the first kept.
import { test } from "node:test";
import { docArgs } from "./docArgs.mjs";
import assert from "node:assert/strict";
import { instantiateCore } from "./wasm.mjs";
import { REQUEST, readFrame } from "../abi.js";
import { requestsOf } from "../dom.js";
import { makeCore } from "../host.js";
import { createKeeper } from "../keep.js";
import { relayFromRun } from "../relay.js";

const DOC = `bench 1
use view { Node, View, el, text }

record State { persist ticks: int = 0, seen: int = 0 }
pub builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn clock(p: Day) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day) {
    st.ticks += p.step
    st.seen += 1
  }
}
pub let day = Day()

pub ui Day {
  /// Count
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text("ticks {st.ticks}")]) }
}
`;

/** A `claude` with `db` and `user` over one map, which outlives a page. */
function artifact(docs = new Map()) {
  const col = (path) => ({
    get: async () => {
      const found = [...docs].filter(([k]) => k.startsWith(`${path}/`));
      return { empty: !found.length, metadata: { fromCache: false }, docs: found.map(([k, v]) => ({ id: k.slice(path.length + 1), data: () => v })) };
    },
    doc: (id) => ({ set: async (data) => { docs.set(`${path}/${id}`, data); } }),
  });
  return { docs, host: { claude: { use: async (name) => (name === "db" ? { collection: col } : { id: async () => "u1" }) }, location: { pathname: "/" } } };
}

const settle = () => new Promise((r) => setImmediate(r));

/** A page on `store`: both cores, the text settled and run, and a pump that carries the run worker's requests. */
async function page(store, denied = "") {
  const editor = makeCore((await instantiateCore()).instance.exports);
  const runner = makeCore((await instantiateCore()).instance.exports);
  const send = (core, op, ...args) => core.run(op, args).buf;
  const kept = createKeeper(store.host);
  const log = [];
  /** @type {Promise<unknown>[]} */
  const waiting = [];
  const carry = (buf) => {
    if (!(buf instanceof ArrayBuffer)) return;
    const f = readFrame(buf);
    for (const r of requestsOf(f)) {
      log.push(r.kind);
      relayFromRun(f, r, /** @type {any} */ ({
        kept,
        say: (m) => log.push(m),
        reopened: () => {},
        live: async (op, args) => { carry(send(runner, op, ...args)); },
        core: async (op, args) => {
          if (op !== "report") return;
          const shown = send(editor, "report", ...args);
          if (shown instanceof ArrayBuffer) {
            log.push("shown");
            carry(send(runner, "liveshow", 0));
          }
        },
      }));
    }
  };
  send(runner, "livehost", "artifact", denied);
  send(editor, "init");
  send(editor, "loadTexts", ...docArgs("day.bench", DOC, 0));
  const settled = readFrame(send(editor, "tick", 400));
  const job = requestsOf(settled).find((q) => q.kind === REQUEST.RUN);
  assert.ok(job);
  const report = send(runner, "runjob", settled.blob.slice(job.a, job.a + job.b));
  // as the page does: views are asked for only once the editor core takes a report
  if (send(editor, "report", report) instanceof ArrayBuffer) {
    carry(send(runner, "liveshow", 0));
  }
  for (let i = 0; i < 20; i++) await settle();
  const frames = async (from, to) => {
    for (let ms = from; ms <= to; ms += 100) {
      carry(send(runner, "liveframe", ms));
      await settle();
    }
  };
  // what the page asks as it is hidden (`watchHiding`)
  const hide = async () => {
    carry(send(runner, "livekeep"));
    await settle();
  };
  return { log, frames, hide, waiting };
}

test("a value kept in an artifact's db survives a reload", async () => {
  const store = artifact();
  const first = await page(store);
  assert.ok(first.log.includes(REQUEST.KEPT_LOAD), "the run asks for the store before it starts");
  await first.frames(0, 2000);
  assert.ok(first.log.includes(REQUEST.KEPT_SAVE), "and says what to keep as it plays");
  const doc = store.docs.get("data/users/u1/persist:day");
  assert.ok(doc, [...store.docs.keys()].join());
  const kept = JSON.parse(doc.v).ticks;
  assert.ok(kept >= 2, doc.v);
  assert.deepEqual(Object.keys(JSON.parse(doc.v)), ["ticks"]);

  // a reload: new cores, the same store
  const second = await page(store);
  await second.frames(0, 2000);
  const after = JSON.parse(store.docs.get("data/users/u1/persist:day").v).ticks;
  assert.ok(after > kept, `the second visit counts on from ${kept}: ${after}`);
});

test("a hidden page keeps the steps the playing run had not yet said", async () => {
  const store = artifact();
  const first = await page(store);
  // the run is asked at most twice a second, so the last steps wait in it
  await first.frames(0, 300);
  const ticks = () => JSON.parse(store.docs.get("data/users/u1/persist:day")?.v ?? "{}").ticks ?? 0;
  const before = ticks();
  await first.hide();
  assert.ok(ticks() > before, `${before} then ${ticks()}`);
});

test("a run held for the store still has its report taken, so its views are shown", async () => {
  const first = await page(artifact());
  assert.ok(first.log.includes(REQUEST.KEPT_LOAD));
  assert.ok(first.log.includes("shown"), "the editor core takes the report of the run that waited");
});
