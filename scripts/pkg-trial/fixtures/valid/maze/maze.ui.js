import { defineUI } from "kit/define";
import { maze } from "./maze.grammar.js";

// The passing fixture for the maze package: three readouts, and no view (it is shown by its text).
export const mazeUI = defineUI(maze, {
  tiles: {
    score: {
      title: "Score",
      body: [
        { kind: "stat", label: "score", value: "score" },
        { kind: "stat", label: "coins left", value: "coinsLeft", badIf: (s) => s.coinsLeft > 0 && s.t > 60 },
        { kind: "check", label: "all coins", expect: (s) => s.coinsLeft === 0 },
      ],
    },
  },
});
