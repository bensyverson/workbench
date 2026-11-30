import { defineUI, split } from "kit/define";
import { rover } from "./rover.grammar.js";

// One render view in the rover's own frame (rover-mark.js): the rover and its trail, on nothing, so a workbench can stack
// it over another package's ground. The four drive buttons are one declared Control, named by the Event input it
// plays; its keys are the page's only keys.
export const roverUI = defineUI(rover, {
  views: {
    rover: { render: "./rover-mark.js", label: "Rover", frame: "d", reads: { driving: (s) => s.drive.up || s.drive.down || s.drive.left || s.drive.right } },
  },
  layout: split("row", [3, 1], "rover", "controls"),
  controls: {
    drive: {
      kind: "buttons", label: "Drive", buttons: ["up", "down", "left", "right"],
      grid: [[null, "up", null], ["left", null, "right"], [null, "down", null]],
      keys: { up: ["ArrowUp", "KeyW"], down: ["ArrowDown", "KeyS"], left: ["ArrowLeft", "KeyA"], right: ["ArrowRight", "KeyD"] },
    },
  },
});
