// A report of probe.js as a few lines of text.

/** @param {any} r  a report, with the scenario's `name`, `workbench` and `frame` */
export function summary(r) {
  const t = r.totals;
  const head = [
    `${r.name}: ${r.workbench}, frame ${r.frame}${r.bare ? ", bare (no spans)" : ""}, ${Math.round(r.ran)} s, ${r.visibility}, ${r.focused ? "focused" : "not focused"}, clock step ${r.resolution} ms${r.startedAt ? `, from ${r.startedAt}` : ""}${r.traces === undefined ? "" : `, ${r.traces} trace charts`}`,
    `  ${t.frames} frames, ${t.long} over the cap, ${t.capped} capped by the driver, longest ${Math.round(t.gapMax)} ms${r.injected ? `, ${r.injected} stalls injected` : ""}`,
    `  long frames by their largest share: ${Object.entries(t.causes).map(([k, n]) => `${k} ${n}`).join(", ") || "none"}`,
    `  the page: ${r.status} | diagnostics ${r.diagnostics} | ${r.slowdowns || "no N001"}`,
    ...(r.errors.length ? [`  errors: ${r.errors.join(" | ")}`] : []),
    "  per bucket, ms: each span's mean a frame / its largest in one frame; `blocked` is the mean a frame the main thread could take no task",
  ];
  const rows = r.buckets.map((/** @type {any} */ b) => {
    const spans = Object.keys(b.busy).sort((x, y) => b.busy[y] - b.busy[x]).map((k) => `${k} ${(b.busy[k] / b.frames).toFixed(2)}/${Math.round(b.max[k])}`);
    return `  ${String(b.from / 1000).padStart(4)} s  ${b.frames} frames, gap ${(b.gapSum / b.frames).toFixed(1)} mean, ${Math.round(b.gapMax)} max, ${b.long} long, ${b.capped} capped | ${[...spans, `blocked ${(b.blocked / b.frames).toFixed(2)}`].join(", ")}`;
  });
  return [...head, ...rows].join("\n");
}
