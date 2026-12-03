import { workbench, page } from "kit/workbench";
import { site } from "site";
import { rover } from "rover";
import { tally } from "tally";
import { glue } from "glue";

// The survey with a rule of the composer's own: a heavy sample slows the rover, until a light one is taken.
// The rule is written here, in the part "pace"; the packages say nothing of it.
const WIDTH = 160;
const HEIGHT = 100;

export default ($) => {
  const ground = site("ground")
    .param("reach", { value: 6, min: 2, max: 20 })
    .size({ width: WIDTH, height: HEIGHT })
    .probe("scout")
    .sample({ at: [50, 50], worth: 13 })
    .sample({ at: [80, 50], worth: 12 })
    .sample({ at: [100, 50], worth: 10 })
    .sample({ at: [145, 70], worth: 3 });
  const scout = rover("scout")
    .param("speed", { value: 30, min: 5, max: 80 })
    .field({ width: WIDTH, height: HEIGHT })
    .start({ at: [20, 50] });
  const log = tally("log").title("Survey");
  const pace = glue("pace")
    .param("heavy", { value: 10, min: 0, max: 20 })
    .param("cruise", { value: 30, min: 10, max: 80 })
    .param("factor", { value: 0.5, min: 0.5, max: 1 })
    .label("rover speed")
    .memory("scale", 1)
    .event("sample", "scale", (r) => r.value > $.heavy ? $.factor : 1)
    .give((m) => $.cruise * m.scale);

  return workbench("survey")
    .part(ground)
    .part(scout)
    .part(log)
    .part(pace)
    .wire(page.out.drive, scout.in.drive)
    .edge(scout.frame.d, ground.frame.m, { scale: 1, offset: [0, 0] })
    .edge(log.frame.c, ground.frame.m, { scale: 1, offset: [2, 2] })
    .wire(scout.out.at, ground.in.probe.scout)
    .wire(ground.out.taken, log.in.mark, { rename: { worth: "points" } })
    .wire(ground.out.left, log.in.left)
    .wire(ground.out.taken, pace.in.event.sample, { rename: { worth: "value" } })
    .wire(pace.out.result, scout.param.speed)
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [ground.view.ground, scout.view.rover, log.view.plate] } },
      { share: 1, cell: { dir: "column", items: [{ share: 2, cell: "controls" }, { share: 1, cell: pace.view.readings }] } },
    ] });
};
