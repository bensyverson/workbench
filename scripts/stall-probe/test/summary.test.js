import { test } from "node:test";
import assert from "node:assert/strict";
import { summary } from "../summary.js";

const report = {
  name: "idle", workbench: "survey", frame: "visible", bare: false, ran: 60, injected: 0, errors: ["boom"],
  visibility: "visible", focused: true, resolution: 1, status: "running", slowdowns: "N001 at T=2: twice", diagnostics: "1",
  totals: { frames: 100, long: 2, capped: 2, gapMax: 210, causes: { "panels: why": 2 } },
  buckets: [{ from: 0, frames: 100, long: 2, capped: 2, gapSum: 2000, gapMax: 210, blocked: 300, busy: { views: 100, "panels: why": 400 }, max: { views: 4, "panels: why": 190 } }],
  long: [],
};

test("a report says what ran, how many frames were long, what the page's own N001 says and where the time went", () => {
  const text = summary(report);
  assert.match(text, /^idle: survey, frame visible, 60 s/);
  assert.match(text, /100 frames, 2 over the cap, 2 capped by the driver, longest 210 ms/);
  assert.match(text, /panels: why 2/);
  assert.match(text, /N001 at T=2: twice/);
  assert.match(text, /boom/);
});

test("each bucket gives the mean gap and each span's time a frame and its largest, the largest first", () => {
  const row = summary(report).split("\n").find((l) => l.trimStart().startsWith("0 s"));
  assert.match(row ?? "", /gap 20\.0 mean, 210 max/);
  assert.match(row ?? "", /panels: why 4\.00\/190, views 1\.00\/4, blocked 3\.00/);
});
