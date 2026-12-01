import { workbench, page } from "kit/workbench";
import { bench } from "bench";

// The reference glue: a Sonnar on a docked page, the section and the performance chart as tabs beside the Controls.
export default ($) => {
  const lens = bench("sonnar")
    .param("sensor", { value: 43.3, min: 4, max: 80 })
    .surface({ radius: 57.0, thickness: 8.0, glass: "619605", semi: 34.5 })
    .surface({ radius: 146.3, thickness: 0.4, glass: "air", semi: 31.5 })
    .surface({ radius: 36.2, thickness: 10.0, glass: "671473", semi: 31.5 })
    .surface({ radius: 110.0, thickness: 6.0, glass: "465657", semi: 25.5 })
    .surface({ radius: -300.0, thickness: 6.8, glass: "689312", semi: 21.5 })
    .surface({ radius: 23.7, thickness: 7.5, glass: "air", semi: 18 })
    .surface({ radius: 0, thickness: 7.5, glass: "air", semi: 15 })
    .surface({ radius: 200.0, thickness: 2.0, glass: "565558", semi: 16 })
    .surface({ radius: 30.7, thickness: 12.0, glass: "671473", semi: 16.5 })
    .surface({ radius: -152.64, thickness: 0, glass: "air", semi: 17 })
    .stop({ index: 6 });
  return workbench("lensbench").part(lens)
    .wire(page.out.aperture, lens.in.aperture)
    .show({ dir: "row", items: [
      { share: 3, cell: { tabs: [lens.view.section, lens.view.performance] } },
      { share: 1, cell: "controls" },
    ] });
};
