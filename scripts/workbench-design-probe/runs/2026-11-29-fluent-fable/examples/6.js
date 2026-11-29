// 6. One of my own: a tile-game bench that tries two rule sets under the same moves.
//
// Packages assumed:
//   tiles: event input `move`; event output `bump`; value output `score`;
//          knob `speed`; views `board` and `bag`.
//   voice: as in example 3 (event input `note`, knobs `cutoff` and `depth`, view `face`).
//
// Two tile games run at once: "mine", which the person writes, and "given", a finished one
// they can read but not change. Every arrow press goes to both games at the same step, one
// speed knob drives both, and each bump in "mine" plays a note on a voice. The page has two
// faces: "Play" (my board, large, with arrow keys) and "Build" (the texts, the given board,
// the voice, and time). A view can be placed once, so my board lives on "Play" only.
// If the run breaks, the page is replaced by the log and the means to go back.
//
// What this language cannot say: a page whose shape depends on what the programs do, such as
// one that shows "You win" when `score` passes 100, or a button that adds a third game while
// the page is open. The pieces and programs are fixed when the file is written; only the
// run breaking can swap what is shown.
import {
  client, from, to, row, column, tabs, editor, problems, log, view, knob, readout,
  transport, timeline, text, button,
} from "workbench/client";

export default client("Tile bench")
  .program("mine", "tiles", "./mine.tiles")
  .program("given", "tiles", "./given.tiles")
  .program("blip", "voice", "./blip.voice")
  .wire(from("mine", "bump"), to("blip", "note"))
  .starts("paused")
  .page(
    tabs(
      column(
        row(
          view("board").of("mine").grow(3),
          column(
            readout("score").of("mine").digits(0).large().label("Score"),
            view("bag").of("mine"),
          ),
        ),
        row(
          button("Left").key("ArrowLeft").sends("move", "left").of("mine", "given"),
          button("Up").key("ArrowUp").sends("move", "up").of("mine", "given"),
          button("Down").key("ArrowDown").sends("move", "down").of("mine", "given"),
          button("Right").key("ArrowRight").sends("move", "right").of("mine", "given"),
          button("Go").key(" ").resumes().large(),
          button("New game").key("n").startsOver(),
        ),
      ).label("Play"),
      column(
        row(
          column(
            editor().of("mine", "blip").grow(3),
            tabs(problems().of("mine", "blip"), log()),
          ),
          column(
            editor().of("given").readOnly().label("Given rules"),
            row(
              column(text("Given"), view("board").of("given"), readout("score").of("given").digits(0)),
              column(view("face"), knob("cutoff"), knob("depth")),
            ),
          ),
        ).grow(4),
        timeline(),
        row(
          transport().step(10),
          knob("speed").of("mine", "given"),
          button("Mute").sets("depth", 0),
          button("Put my rules back").restoresText().of("mine"),
        ),
      ).label("Build"),
    ),
  )
  .whenBroken(
    column(
      text("The game broke. Step back to before it did, or start over.").large(),
      log().of("mine", "given"),
      timeline(),
      transport().step(10),
    ),
  );
