// @ts-nocheck
// uFSS9p: the answer's latency must be paired per worker. The page has two workers (the editor core's and the run
// worker's) with independent message-id counters, so the same id is posted to both; pairing answers to posts by id
// alone matched a liveframe post with a later logtail answer from the other worker and reported its latency as the
// frame's (leaf uFSS9p: a median 277 to 476 ms that per-worker pairing read as 6).
import { test } from "node:test";
import assert from "node:assert/strict";
import { summarize } from "../cadence-stats.js";

test("an id posted to both workers pairs each answer with its own worker's post", () => {
  const posts = [
    { id: 5, op: "liveframe", t: 100, w: 1 },
    { id: 5, op: "logtail", t: 300, w: 2 },
  ];
  // id 5 answered twice: the run worker's liveframe answer at 106, the editor core's logtail answer at 301.
  const answers = [
    { id: 5, t: 106, w: 1, work: 4 },
    { id: 5, t: 301, w: 2, work: 0 },
  ];
  const ops = summarize(posts, answers, 1000, 1);
  assert.equal(ops.liveframe.latMed, 6);
  assert.equal(ops.liveframe.n, 1);
  assert.equal(ops.logtail.latMed, 1);
  assert.equal(ops.logtail.n, 1);
});

test("a post whose worker never answers counts, but adds no latency", () => {
  const posts = [{ id: 1, op: "liveframe", t: 0, w: 1 }];
  const answers = [];
  const ops = summarize(posts, answers, 1000, 1);
  assert.equal(ops.liveframe.n, 1);
  assert.equal(ops.liveframe.latMed, null);
});

test("worker time and the share follow the answer's own time", () => {
  const posts = [
    { id: 1, op: "liveframe", t: 0, w: 1 },
    { id: 2, op: "liveframe", t: 100, w: 1 },
    { id: 3, op: "liveframe", t: 200, w: 1 },
  ];
  const answers = [
    { id: 1, t: 10, w: 1, work: 8 },
    { id: 2, t: 110, w: 1, work: 12 },
    { id: 3, t: 210, w: 1, work: 20 },
  ];
  // The percentile convention drive.mjs has always used: sort[floor(n * f)], not interpolated.
  const ops = summarize(posts, answers, 1000, 2);
  assert.equal(ops.liveframe.workMed, 12);
  assert.equal(ops.liveframe.workP95, 20);
  // (8 + 12 + 20) * 2 over 1000 ms = 8%
  assert.equal(ops.liveframe.workerShare, "8%");
});

test("answers without an id (a slice's frame, a heartbeat) pair with nothing", () => {
  const posts = [{ id: 3, op: "liveevent", t: 0, w: 1 }];
  const answers = [
    { id: undefined, t: 5, w: 1, work: 0 },
    { id: 3, t: 9, w: 1, work: 1 },
  ];
  const ops = summarize(posts, answers, 100, 1);
  assert.equal(ops.liveevent.latMed, 9);
  assert.equal(ops.liveevent.n, 1);
});

test("perSecond counts posts over the wall time", () => {
  const posts = [
    { id: 1, op: "liveframe", t: 0, w: 1 },
    { id: 2, op: "liveframe", t: 500, w: 1 },
  ];
  const answers = [
    { id: 1, t: 10, w: 1, work: 0 },
    { id: 2, t: 510, w: 1, work: 0 },
  ];
  const ops = summarize(posts, answers, 2000, 1);
  assert.equal(ops.liveframe.perSecond, 1);
});