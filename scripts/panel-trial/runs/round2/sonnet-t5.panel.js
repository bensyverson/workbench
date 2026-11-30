export function layout({ jobs }, ui) {
  return ui.col({ pad: 8, gap: 6, height: "fill" },
    ui.text("Render jobs", { bold: true }),
    ui.col({ height: "fill", scroll: true },
      ui.grid({ columns: ["fit", "fit", "fit", "fill"], gap: 6 },
        ...jobs.map((j) => ui.gridRow({ key: j.id },
          ui.text(j.name),
          ui.text(j.owner, { color: "dim" }),
          ui.text(j.state, { color: j.state === "failed" ? "bad" : "good" }),
          ui.meter({ min: 0, max: 100, value: j.percent, width: "fill" }))))),
    ui.button("Clear finished", { send: { act: "clear" } }));
}
const job = (id, name, owner, state, percent) => ({ id, name, owner, state, percent });
export const previews = {
  few: { size: [360, 180], snapshot: { jobs: [job(1, "intro", "mira", "finished", 100), job(2, "title-sequence-final", "dana", "failed", 35)] } },
  many: { size: [360, 180], snapshot: { jobs: Array.from({ length: 25 }, (_, i) => job(i, `shot ${i}`, "mira", "running", (i * 4) % 100)) } },
};
