import { compose, page } from "kit/compose";
import { optic } from "optic";

export default () => {
  const lens = optic("sonnar")
    .surface({ radius: 57.0, thickness: 8.0, glass: "619605", semi: 34.5 })
    .surface({ radius: 146.3, thickness: 0.4, glass: "air", semi: 31.5 })
    .surface({ radius: 36.2, thickness: 10.0, glass: "671473", semi: 31.5 })
    .surface({ radius: 110.0, thickness: 6.0, glass: "465657", semi: 25.5 })
    .surface({ radius: -300.0, thickness: 6.8, glass: "689312", semi: 21.5 })
    .surface({ radius: 23.7, thickness: 7.5, glass: "air", semi: 18 })
    .surface({ radius: 0, thickness: 7.5, glass: "air", semi: 15 })
    .surface({ radius: 200.0, thickness: 2.0, glass: "565558", semi: 16 })
    .surface({ radius: 30.7, thickness: 12.0, glass: "671473", semi: 16.5 })
    .surface({ radius: -152.64, thickness: 0, glass: "air", semi: 17 });
  return compose("bench").part(lens)
    .wire(page.out.field, lens.in.field)
    .wire(page.out.aperture, lens.in.aperture)
    .show(lens);
};
