import { glue } from "../glue.grammar.js";

// The difference of two numbers other parts send.
export default () => glue("difference")
  .label("difference")
  .value("first")
  .value("second")
  .give((m, v) => v.first - v.second);
