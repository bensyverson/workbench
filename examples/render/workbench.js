import { workbench, page } from "kit/workbench";
import { pins } from "pins";
import { tag } from "tag";

// The render-view fixture (kit/view): every view here is a pure render function in the kit's shell element. The board
// is a framed SVG with a handle per Grip (one Grip has `each`); the panel is HTML with native inputs and no frame; the
// plate is stacked over the board by an edge that mirrors x, so its label shows the shell flipping text back.
export default () => {
  const board = pins("board")
    .param("tilt", { value: 0, min: -40, max: 40 })
    .pin({ at: [40, 30] })
    .pin({ at: [150, 20] })
    .pin({ at: [120, 75] });
  const plate = tag("plate");
  return workbench("render-fixture").part(board).part(plate)
    .wire(page.out.title, board.in.title)
    .wire(page.out.gain, board.in.gain)
    .wire(page.out.on, board.in.on)
    .wire(page.out.mode, board.in.mode)
    .wire(board.out.gain, plate.in.n)
    .edge(plate.frame.c, board.frame.u, { scale: [-6, 6], offset: [195, 62] })
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [board.view.board, plate.view.plate] } },
      { share: 2, cell: { tabs: [board.view.panel, "controls"] } },
    ] });
};
