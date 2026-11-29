// A cemented achromat with a stop in front of it. The page's field and aperture
// Controls are wired to it.
import { compose, page } from "kit/compose";
import { lens } from "lensbench";

export default () => {
  const achromat = lens("achromat")
    .field(5)
    .aperture(5.6)
    .film({ width: 36, height: 24 })
    .surface({ thickness: 12, semiDiameter: 14, stop: true })
    .surface({ radius: 83, thickness: 7, glass: "619605", semiDiameter: 18 })
    .surface({ radius: -47, thickness: 3, glass: "689312", semiDiameter: 18 })
    .surface({ radius: -132, semiDiameter: 18 });

  return compose("lens-bench").part(achromat)
    .wire(page.out.field, achromat.in.field)
    .wire(page.out.fnumber, achromat.in.fnumber)
    .show(achromat);
};
