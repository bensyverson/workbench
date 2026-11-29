import { tally } from "../tally.grammar.js";

// A tally alone: nothing sends it a find, so it stays at none.
export default ($) => tally("log").title("Survey");
