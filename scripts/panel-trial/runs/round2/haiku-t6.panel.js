const JOB_STATES = ["waiting", "running", "failed", "finished"];

function job(ui, j, paused) {
  const failed = j.state === "failed";
  return ui.col(
    { key: j.id, pad: [4, 8], gap: 2, line: ["bottom"], background: failed ? "shade" : undefined },
    ui.row(
      { gap: 6, alignItems: "center" },
      ui.text(j.title, { bold: true, maxLines: 1, width: "fill", color: failed ? "bad" : undefined }),
      ui.text(j.state, { color: failed ? "bad" : "dim" }),
    ),
    ui.text(j.owner, { color: "dim", maxLines: 1 }),
    ui.meter({ min: 0, max: j.total, value: j.done, tone: failed ? "bad" : "accent" }),
    ui.text(j.log, { color: "dim", wrap: true, maxLines: 2, width: "fill" }),
    failed
      ? ui.button("Retry", { tone: "bad", disabled: paused, send: { control: "job", value: { id: j.id } } })
      : null,
  );
}

function list(ui, jobs, paused, emptyText) {
  return ui.col(
    { width: "fill", height: "fill", scroll: true },
    jobs.length === 0 ? ui.col({ pad: 8 }, ui.text(emptyText, { color: "dim" })) : null,
    ...jobs.map((j) => job(ui, j, paused)),
  );
}

export function layout(snapshot, ui) {
  const running = snapshot.jobs.filter((j) => j.state === "running").length;
  const failed = snapshot.jobs.filter((j) => j.state === "failed");
  const heading = ui.row(
    { pad: [6, 8], gap: 8, alignItems: "center", line: ["bottom"] },
    ui.text(`${running} running, ${failed.length} failed`, { bold: true }),
    ui.space({ width: "fill" }),
    ui.button(snapshot.paused ? "Resume" : "Pause", {
      tone: "accent",
      send: { param: "paused", value: !snapshot.paused },
    }),
  );
  return ui.col(
    { height: "fill" },
    heading,
    ui.tabs(
      { labels: ["Queue", "Failed"], height: "fill" },
      list(ui, snapshot.jobs, snapshot.paused, "No jobs"),
      list(ui, failed, snapshot.paused, "No failed jobs"),
    ),
  );
}

function makeJob(i, overrides = {}) {
  const total = 5 + (i % 9);
  return {
    id: `job-${i}`,
    title: `Build artifact ${i}`,
    owner: `owner${i % 5}`,
    state: JOB_STATES[i % JOB_STATES.length],
    done: i % (total + 1),
    total,
    log: `step ${i}: compiling module ${i} of ${total}`,
    ...overrides,
  };
}

const manyJobs = Array.from({ length: 100 }, (_, i) => makeJob(i));
const fewJobs = [
  makeJob(0, { state: "running", title: "Render thumbnails", owner: "ana" }),
  makeJob(1, { state: "failed", title: "Upload archive", owner: "ben", log: "connection reset by peer" }),
  makeJob(2, { state: "finished", title: "Index files", owner: "cy" }),
];
const longJobs = [
  makeJob(100, {
    state: "failed",
    title: "Reconcile the quarterly ledger across every regional subsidiary and archive the reconciled output",
    owner: "a.very.long.owner.name.that.keeps.going@example.test",
    log: "error: the ledger export for region 7 was rejected because the checksum on row 40211 did not match the value recorded in the manifest, so the whole batch was held back for review by an operator",
  }),
  makeJob(101, {
    state: "running",
    title: "Short",
    log: "ok",
  }),
];

export const previews = {
  empty: { size: [400, 300], snapshot: { jobs: [], paused: false } },
  few: { size: [400, 300], snapshot: { jobs: fewJobs, paused: false } },
  many: { size: [400, 300], snapshot: { jobs: manyJobs, paused: false } },
  long: { size: [400, 300], snapshot: { jobs: longJobs, paused: false } },
  paused: { size: [400, 300], snapshot: { jobs: fewJobs, paused: true } },
  narrow: { size: [260, 300], snapshot: { jobs: [...fewJobs, ...longJobs], paused: false } },
};
