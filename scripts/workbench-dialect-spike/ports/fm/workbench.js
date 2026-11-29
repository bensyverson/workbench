// An FM synth sketch: two voices of one package and a mixer. Neither a founding example nor a trial. The depth
// Control is shared by name and wired to both voices; each voice's cutoff is its own (its UI gives it `to`); the
// mixer's level is the mixer's.
import { workbench } from "workbench";

export default ($) => workbench("fm-duo")
  .clock("display")
  .part("lead", { package: "voice", program: "parts/lead.js" })
  .part("bass", { package: "voice", program: "parts/bass.js" })
  .part("mix", { package: "mixer", program: "parts/mix.js" })
  .wire("page.out.depth", "lead.in.depth")
  .wire("page.out.depth", "bass.in.depth")
  .wire("page.out.tag", "lead.in.tag")
  .wire("page.out.tag", "bass.in.tag")
  .wire("page.out.level", "mix.in.level")
  .wire("lead.out.depth", "mix.in.a")
  .wire("bass.out.depth", "mix.in.b")
  .split("voices", "column", [1, 1], ["lead.view.face", "bass.view.face"])
  .tabs("side", ["mix.view.meter", "controls"])
  .split("root", "row", [2, 1], ["voices", "side"])
  .show("root");
