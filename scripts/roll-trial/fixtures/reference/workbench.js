import { compose, page } from "kit/compose";
import { roll } from "roll";

export default () => {
  const part = roll("scale")
    .note({ row: 8, start: 0, length: 2 })
    .note({ row: 4, start: 4, length: 4 });
  return compose("pianoroll").part(part)
    .wire(page.out.cell, part.in.cell)
    .wire(page.out.scroll, part.in.scroll)
    .show(part);
};
