import { workbench, page } from "kit/workbench";
import { site } from "site";
import { rover } from "rover";
import { tally } from "tally";
import { diagnostics } from "diagnostics";

// The survey: three packages' pictures shown as one. The ground is at the bottom of the stack, the rover's view over
// it (their frames are both meters, joined one to one), and the tally's plate in the top left corner (its cells are
// meters, two in from the corner). The list of what is wrong beside them is a tool, no part of the survey.
// No package knows another: the rover's position reaches the site over a wire, each
// sample the site takes reaches the tally as a record, and the drive buttons reach the rover from the page's keys.
const WIDTH = 160;
const HEIGHT = 100;

export default () => {
  const ground = site("ground")
    .param("reach", { value: 6, min: 2, max: 20 })
    .size({ width: WIDTH, height: HEIGHT })
    .probe("scout")
    .sample({ at: [40, 50], worth: 2 })
    .sample({ at: [70, 20], worth: 5 })
    .sample({ at: [120, 30], worth: 8 })
    .sample({ at: [100, 80], worth: 3 })
    .sample({ at: [145, 70], worth: 13 });
  const scout = rover("scout")
    .param("speed", { value: 30, min: 5, max: 80 })
    .field({ width: WIDTH, height: HEIGHT })
    .start({ at: [20, 50] });
  const log = tally("log").title("Survey");

  return workbench("survey")
    .part(ground)
    .part(scout)
    .part(log)
    .wire(page.out.drive, scout.in.drive)
    .edge(scout.frame.d, ground.frame.m, { scale: 1, offset: [0, 0] })
    .edge(log.frame.c, ground.frame.m, { scale: 1, offset: [2, 2] })
    .wire(scout.out.at, ground.in.probe.scout)
    .wire(ground.out.taken, log.in.mark, { rename: { worth: "points" } })
    .wire(ground.out.left, log.in.left)
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [ground.view.ground, scout.view.rover, log.view.plate] } },
      { share: 1, cell: "controls" },
      { share: 1, cell: diagnostics.view.problems },
    ] });
};
