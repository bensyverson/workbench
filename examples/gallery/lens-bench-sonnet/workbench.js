import { workbench, page } from "kit/workbench";
import { lens } from "lensbench";

export default ($) => {
  const sonnar = lens("sonnar")
    .param("sensor", { value: 43.27, min: 5, max: 120 })
    .param("fnumber", { value: 2, min: 1, max: 16 })
    .surface({ radius: 57.0, t: 8.0, glass: "619605", size: 34.5 })
    .surface({ radius: 146.3, t: 0.4, glass: "air", size: 31.5 })
    .surface({ radius: 36.2, t: 10.0, glass: "671473", size: 31.5 })
    .surface({ radius: 110.0, t: 6.0, glass: "465657", size: 25.5 })
    .surface({ radius: -300.0, t: 6.8, glass: "689312", size: 21.5 })
    .surface({ radius: 23.7, t: 7.5, glass: "air", size: 18.0 })
    .surface({ radius: 0, t: 7.5, glass: "air", size: 15.0, stop: true })
    .surface({ radius: 200.0, t: 2.0, glass: "565558", size: 16.0 })
    .surface({ radius: 30.7, t: 12.0, glass: "671473", size: 16.5 })
    .surface({ radius: -152.64, glass: "air", size: 17.0 });
  return workbench("lensbench")
    .part(sonnar)
    .wire(page.out.aperture, sonnar.in.aperture)
    .wire(page.out.rays, sonnar.in.rays)
    .wire(page.out.chart, sonnar.in.chart)
    .show({ dir: "row", items: [
      { share: 3, cell: { tabs: [sonnar.view.section, sonnar.view.fan] } },
      { share: 1, cell: "controls" },
    ] });
};
