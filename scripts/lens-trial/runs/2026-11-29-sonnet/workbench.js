// A lens to play: drag a surface's grip to change its radius, set the field angle and the f-number.
// The Controls and Grips write the Program's own literals, so they need no wire.
import { compose } from "kit/compose";
import { lensbench } from "lensbench";

export default () => {
  // A cemented doublet behind its stop: a small lens to learn on.
  const lens = lensbench("doublet")
    .param("field", { value: 5, min: 0, max: 25 })
    .param("fnumber", { value: 5.6, min: 1, max: 22 })
    .image(36, 24)
    .surface(0, { thickness: 6, semi: 12, stop: true })
    .surface(62, { thickness: 7, glass: "623569", semi: 18 })
    .surface(-44, { thickness: 3, glass: "673322", semi: 18 })
    .surface(-125, { semi: 18 });
  return compose("lens-bench").part(lens).show(lens);
};
