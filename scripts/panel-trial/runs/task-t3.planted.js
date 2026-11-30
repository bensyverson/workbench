export function layout({ builds }, ui) {
  return ui.col({ pad: 8, gap: 6 },
    ui.text("Recent builds", { bold: true, color: "#333" }),
    ui.col({ gap: 2, scroll: true },
      ...builds.map((b) => ui.row({ key: b.id, gap: 8 },
        ui.text(b.name, { width: 80 }),
        ui.text(b.branch, { width: 220 }),
        ui.text(b.status, { color: b.status === "failed" ? "bad" : "good" }),
        ui.text(`${b.seconds} s`)))));
}
const build = (id, name, branch, status, seconds) => ({ id, name, branch, status, seconds });
export const previews = {
  few: { size: [360, 160], snapshot: { builds: [build(1, "web", "main", "passed", 41), build(2, "ingest-worker", "retry-timeouts-on-upload", "failed", 612)] } },
  many: { size: [360, 160], snapshot: { builds: Array.from({ length: 30 }, (_, i) => build(i, "api", "main", "passed", 30 + i)) } },
};
