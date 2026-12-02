import { workbench, page } from "kit/workbench";
import { site } from "site";
import { rover } from "rover";
import { tally } from "tally";
import { diagnostics } from "diagnostics";

// The survey with two rovers, for the request "make two rovers and make them both add to the tally". The ground
// declares a probe for each rover by name and each rover's position is wired to the probe of its name; a sample
// within reach of either probe is taken once and reaches the one tally.
const WIDTH = 160;
const HEIGHT = 100;

export default () => {
  const ground = site("ground")
    .param("reach", { value: 6, min: 2, max: 20 })
    .size({ width: WIDTH, height: HEIGHT })
    .probe("scout")
    .probe("ranger")
    .sample({ at: [40, 50], worth: 2 })
    .sample({ at: [70, 20], worth: 5 })
    .sample({ at: [120, 30], worth: 8 })
    .sample({ at: [100, 80], worth: 3 })
    .sample({ at: [145, 70], worth: 13 });
  const scout = rover("scout")
    .param("speed", { value: 30, min: 5, max: 80 })
    .field({ width: WIDTH, height: HEIGHT })
    .start({ at: [20, 50] });
  const ranger = rover("ranger")
    .param("speed", { value: 30, min: 5, max: 80 })
    .field({ width: WIDTH, height: HEIGHT })
    .start({ at: [100, 80] });
  const log = tally("log").title("Survey");

  return workbench("survey-two-rovers")
    .part(ground)
    .part(scout)
    .part(ranger)
    .part(log)
    .wire(page.out.drive, scout.in.drive)
    .wire(page.out.drive, ranger.in.drive)
    .edge(scout.frame.d, ground.frame.m, { scale: 1, offset: [0, 0] })
    .edge(ranger.frame.d, ground.frame.m, { scale: 1, offset: [0, 0] })
    .edge(log.frame.c, ground.frame.m, { scale: 1, offset: [2, 2] })
    .wire(scout.out.at, ground.in.probe.scout)
    .wire(ranger.out.at, ground.in.probe.ranger)
    .wire(ground.out.taken, log.in.mark, { rename: { worth: "points" } })
    .wire(ground.out.left, log.in.left)
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [ground.view.ground, scout.view.rover, ranger.view.rover, log.view.plate] } },
      { share: 1, cell: "controls" },
      { share: 1, cell: diagnostics.view.problems },
    ] });
};
