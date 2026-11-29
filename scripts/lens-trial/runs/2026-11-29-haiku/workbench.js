import { compose, page } from "kit/compose";
import { lens } from "lens";

// The workbench: one Sonnar, f/2 (the prescription in prescriptions/sonnar.json),
// with the page's aperture and field controls wired to it, and its cross-section shown.
export default ($) => {
  const sonnar = lens("Sonnar, f/2")
    .param("fNumber", { value: 2, min: 1, max: 22 })
    .param("fieldAngle", { value: 10, min: 0, max: 21 })
    .param("imageHeight", { value: 24, min: 1, max: 60 })
    .surface({ radius: 57.0, thickness: 8.0, glass: "619605", size: 34.5 })
    .surface({ radius: 146.3, thickness: 0.4, glass: "air", size: 31.5 })
    .surface({ radius: 36.2, thickness: 10.0, glass: "671473", size: 31.5 })
    .surface({ radius: 110.0, thickness: 6.0, glass: "465657", size: 25.5 })
    .surface({ radius: -300.0, thickness: 6.8, glass: "689312", size: 21.5 })
    .surface({ radius: 23.7, thickness: 7.5, glass: "air", size: 18.0 })
    .surface({ thickness: 7.5, glass: "air", size: 15.0, stop: true })
    .surface({ radius: 200.0, thickness: 2.0, glass: "565558", size: 16.0 })
    .surface({ radius: 30.7, thickness: 12.0, glass: "671473", size: 16.5 })
    .surface({ radius: -152.64, glass: "air", size: 17.0 });

  return compose("lens-bench")
    .part(sonnar)
    .wire(page.out.aperture, sonnar.in.aperture)
    .wire(page.out.field, sonnar.in.field)
    .show(sonnar);
};
