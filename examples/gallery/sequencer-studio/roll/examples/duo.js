import { roll } from "../roll.grammar.js";

export default ($) => roll("duo")
  .param("seconds", { value: 6, min: 2, max: 20 })
  .range({ low: 48, high: 84 })
  .track("one", { label: "One", hue: 30 })
  .track("two", { label: "Two", hue: 200 });
