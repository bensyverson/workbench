// The views the hit test is compared on. Each draws into one 600 by 300 svg (scene.js), or is a workbench kept in fixtures/ (the
// stack), and names what it is for. They serve more than the founding examples: a panel of buttons, a bar chart (no game),
// round shapes, a layered pane. Small controls (the panel's handles, the round fixture's dot) sit where the core's 12 px aim
// reaches them from outside their shape, so the aim shows in the numbers.

import { Scene, f } from "./scene.js";

/**
 * @typedef {{ dir: string, file: string, packages: string[], pane: string, tab: string, readout: string, unit: number, labels: string[] }} Stacked
 *   a workbench file kept in the repository (paths from the root; `packages` from `dir`): the pane the presses go to, the title
 *   of its tab in the page, the pane that reads back what was heard, the pixels to a unit of the frame it is drawn in, and what each control is, by id
 * @typedef {{
 *   name: string,
 *   why: string,
 *   scene?: (s: Scene) => string[],
 *   stack?: Stacked,
 *   refuses?: readonly string[],
 * }} Fixture a view drawn from one `Scene`; `refuses` names the controls (by description) the core says it cannot aim at: points
 *   where the browser reaches one are listed, not compared
 */

const translate = (/** @type {number} */ x, /** @type {number} */ y) => `.translate(x: ${f(x)}, y: ${f(y)})`;
const rotate = (/** @type {number} */ degrees) => `.rotate(degrees: ${f(degrees)})`;
const scale = (/** @type {number} */ x, /** @type {number} */ y) => `.scale(x: ${f(x)}, y: ${f(y)})`;
const ink = (/** @type {string} */ of) => `.ink(of: .${of})`;

/** @type {readonly Fixture[]} */
export const FIXTURES = [
  {
    name: "panels",
    why: "the plain case: a panel of buttons side by side, and small handles the core's 12 px aim reaches from outside their shapes",
    scene: (s) => {
      const out = [];
      for (let r = 0; r < 3; r++) for (let c = 0; c < 5; c++) out.push(s.rect(`button ${r},${c}`, 20 + c * 100, 20 + r * 60, 80, 40));
      for (let i = 0; i < 6; i++) out.push(s.rect(`handle ${i}`, 56 + i * 90, 220, 8, 8));
      out.push(s.rect("wide bar", 20, 250, 540, 14));
      return out;
    },
  },
  {
    name: "overlap",
    why: "controls drawn over controls: the last drawn wins where shapes overlap, whether the later one is larger or smaller, and a group's gap shows what lies under it",
    scene: (s) => [
      s.rect("big under", 20, 20, 240, 150),
      s.rect("middle over big", 100, 60, 200, 110),
      s.rect("small over middle", 190, 100, 50, 50),
      s.rect("sliver over all", 130, 20, 10, 200),
      s.rect("first of the pair", 330, 30, 120, 120),
      s.rect("second of the pair, smaller", 370, 70, 40, 40),
      s.rect("under the group's gap", 330, 200, 60, 60),
      s.g("corner pair", [], [s.cover("rect", "x: 320.0, y: 190.0, width: 20.0, height: 20.0"), s.cover("rect", "x: 380.0, y: 250.0, width: 20.0, height: 20.0")]),
      s.rect("covered entirely", 480, 40, 30, 30),
      s.rect("covers it", 470, 30, 60, 60),
    ],
  },
  {
    name: "translate",
    why: "a group moved by translate, nested translates, and a control in a moved group drawn over one outside it",
    scene: (s) => [
      s.rect("outside", 20, 20, 120, 80),
      s.g(null, [translate(200, 40)], [s.rect("moved a", 0, 0, 100, 60), s.rect("moved b", 120, 0, 60, 60)]),
      s.g(null, [translate(100, 160)], [s.g(null, [translate(50, 30)], [s.rect("nested", 0, 0, 90, 70)]), s.rect("beside nested", 0, 0, 40, 40)]),
      s.g("a control group", [translate(430, 40)], [s.cover("rect", "x: 0.0, y: 0.0, width: 50.0, height: 50.0"), s.cover("rect", "x: 80.0, y: 60.0, width: 50.0, height: 50.0")]),
      s.rect("over the moved group", 220, 60, 40, 40),
    ],
  },
  {
    name: "scale",
    why: "a group scaled up, down and mirrored: the control's box is scaled with it, and a mirrored group's box lands on the other side of its origin",
    scene: (s) => [
      s.g(null, [translate(20, 20), scale(2, 1)], [s.rect("stretched", 0, 0, 80, 60)]),
      s.g(null, [translate(250, 20), scale(0.5, 0.5)], [s.rect("shrunk", 0, 0, 200, 120), s.rect("shrunk neighbor", 220, 0, 100, 120)]),
      s.g(null, [translate(560, 160), scale(-1, 1)], [s.rect("mirrored", 0, 0, 120, 60), s.rect("mirrored far", 140, 0, 60, 60)]),
      s.g(null, [translate(20, 160), scale(1.5, 3), scale(0.5, 0.5)], [s.rect("scaled twice", 0, 0, 100, 40)]),
      s.g(null, [translate(250, 230), scale(3, 3)], [s.rect("tiny, scaled up", 0, 0, 20, 10)]),
    ],
  },
  {
    name: "quarter-turn",
    why: "a group turned a quarter, a half and three quarters (the transforms the core honors) and one turned 30 degrees, which the core refuses to aim at and does not guess",
    scene: (s) => [
      s.g(null, [translate(120, 30), rotate(90)], [s.rect("turned 90", 0, 0, 100, 50)]),
      s.g(null, [translate(300, 100), rotate(180)], [s.rect("turned 180", 0, 0, 100, 50)]),
      s.g(null, [translate(400, 30), rotate(270)], [s.rect("turned 270", 0, 0, 80, 40), s.rect("turned 270 b", 100, 0, 40, 40)]),
      s.g(null, [translate(30, 200), rotate(90), scale(1, 1.5)], [s.rect("turned and scaled", 0, 0, 40, 60)]),
      s.g(null, [translate(480, 220), rotate(30)], [s.rect("turned 30, refused", 0, 0, 80, 40)]),
    ],
    refuses: ["turned 30, refused"],
  },
  {
    name: "covers",
    why: "plain shapes over controls: a rect, a circle and a turned square cover what they paint (and only that); a shape with no paint covers nothing; a shape drawn before the control is no cover",
    scene: (s) => [
      s.rect("under a rect cover", 20, 20, 100, 80),
      s.plate(70, 20, 80, 50),
      s.rect("under a circle cover", 200, 20, 100, 100),
      s.cover("circle", "cx: 200.0, cy: 20.0, r: 50.0"),
      s.rect("under a turned square", 20, 160, 140, 100),
      s.g(null, [translate(160, 160), rotate(45)], [s.plate(-25, -25, 50, 50)]),
      s.rect("under a veil", 360, 20, 100, 80),
      s.plate(350, 10, 120, 100, "fill: .noPaint"),
      s.plate(360, 160, 100, 80),
      s.rect("over a plate drawn first", 380, 180, 60, 40),
      s.rect("under a faint cover", 500, 20, 80, 80),
      s.plate(500, 20, 40, 80, "opacity: 0.2"),
    ],
  },
  {
    name: "chart",
    why: "a non-game view: a bar chart, with a plot background, six clickable bars, a legend whose swatches pick a series, and a band drawn over the bars' tops",
    scene: (s) => {
      const out = [s.plate(40, 20, 420, 240, `fill: ${ink("shade")}`)];
      const heights = [90, 150, 60, 200, 120, 30];
      heights.forEach((h, i) => out.push(s.rect(`bar ${i}`, 60 + i * 66, 260 - h, 48, h, `fill: ${ink("accent")}`)));
      ["series a", "series b", "series c"].forEach((name, i) => out.push(s.rect(`legend ${name}`, 490, 40 + i * 40, 24, 24, `fill: ${ink("good")}`)));
      out.push(s.plate(40, 60, 420, 12, `fill: ${ink("warn")}`));
      return out;
    },
  },
  {
    name: "round",
    why: "circles and ellipses that are controls, and ones drawn over controls: the core presses a circle by its square box and cannot aim at an ellipse; a stroke-only outline over a control is hit by the page and unmodeled by the core",
    scene: (s) => [
      s.circle("circle control", 90, 90, 60),
      s.ellipse("ellipse control", 290, 90, 80, 40),
      s.rect("under an outline", 420, 40, 140, 100),
      s.cover("circle", `cx: 490.0, cy: 90.0, r: 40.0, fill: .noPaint, stroke: ${ink("bad")}, strokeWidth: 10.0`),
      s.rect("under a disc", 40, 190, 140, 90),
      s.cover("circle", "cx: 110.0, cy: 235.0, r: 30.0"),
      s.circle("small dot", 300, 230, 6),
      s.rect("rect under the circle", 380, 210, 100, 60),
      s.circle("circle over rect", 410, 235, 36),
    ],
  },
  {
    name: "stack",
    why: "a stacked workbench pane: a floor of controls, a `hits: .all` layer over it (it takes every point of its box, so the floor is never reached) and a `hits: .marked` layer on top (only its controls take a point); framed, so the points are in the frame's units",
    stack: {
      dir: "scripts/host-conformance/hit/fixtures/stack",
      file: "stack.bench",
      packages: ["packages/pad"],
      pane: "a.floor + a.veil + a.top",
      tab: "a.view.floor + a.view.veil + a.view.top",
      readout: "a.readout",
      unit: 10,
      labels: ["floor left", "floor right", "floor wide", "veil control", "top right", "top middle"],
    },
  },
];
