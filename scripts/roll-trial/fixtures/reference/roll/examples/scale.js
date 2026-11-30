import { roll } from "../roll.grammar.js";

export default () => roll("scale")
  .note({ row: 8, start: 0, length: 2 })
  .note({ row: 6, start: 2, length: 1 })
  .note({ row: 4, start: 4, length: 4 })
  .note({ row: 2, start: 20, length: 2 });
