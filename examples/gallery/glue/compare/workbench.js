import { workbench, page } from "kit/workbench";
import { lens } from "lensbench";
import { glue } from "glue";

// The Sonnar beside a singlet, and the difference of their focal lengths. The subtraction is written here, in the part "gap".
export default ($) => {
  const sonnar = lens("sonnar")
    .param("sensor", { value: 43.27, min: 5, max: 120 })
    .param("fnumber", { value: 2, min: 0.7, max: 22 })
    .param("objdist", { value: 1000000, min: 150, max: 1000000 })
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
  const singlet = lens("singlet")
    .param("sensor", { value: 21.64, min: 5, max: 120 })
    .param("fnumber", { value: 5.6, min: 0.7, max: 22 })
    .param("objdist", { value: 1000000, min: 150, max: 1000000 })
    .surface({ radius: 0, t: 10, glass: "air", size: 12, stop: true })
    .surface({ radius: 104, t: 6, glass: "517642", size: 14 })
    .surface({ radius: -104, glass: "air", size: 14 });
  const gap = glue("gap")
    .label("EFL difference, mm")
    .value("singlet")
    .value("sonnar")
    .give((m, v) => v.singlet - v.sonnar);
  return workbench("compare")
    .part(sonnar)
    .part(singlet)
    .part(gap)
    .wire(sonnar.out.efl, gap.in.value.sonnar)
    .wire(singlet.out.efl, gap.in.value.singlet)
    .clock("none")
    .wire(page.out.format, sonnar.in.format)
    .wire(page.out.format, singlet.in.format)
    .wire(page.out.row, sonnar.in.row)
    .wire(page.out.row, singlet.in.row)
    .wire(page.out.focus, sonnar.in.focus)
    .wire(page.out.focus, singlet.in.focus)
    .wire(page.out.autofocus, sonnar.in.autofocus)
    .wire(page.out.autofocus, singlet.in.autofocus)
    .wire(page.out.wave, sonnar.in.wave)
    .wire(page.out.wave, singlet.in.wave)
    .wire(page.out.field, sonnar.in.field)
    .wire(page.out.field, singlet.in.field)
    .wire(page.out.rays, sonnar.in.rays)
    .wire(page.out.rays, singlet.in.rays)
    .wire(page.out.mtfmax, sonnar.in.mtfmax)
    .wire(page.out.mtfmax, singlet.in.mtfmax)
    .wire(page.out.wspot, sonnar.in.wspot)
    .wire(page.out.wspot, singlet.in.wspot)
    .wire(page.out.wfocal, sonnar.in.wfocal)
    .wire(page.out.wfocal, singlet.in.wfocal)
    .wire(page.out.wtrack, sonnar.in.wtrack)
    .wire(page.out.wtrack, singlet.in.wtrack)
    .show({ dir: "row", items: [
      { share: 5, cell: { dir: "column", items: [
        { share: 5, cell: sonnar.view.section },
        { share: 4, cell: { tabs: [sonnar.view.prescription, sonnar.view.spot, sonnar.view.fan, sonnar.view.mtf, sonnar.view.aberr] } },
      ] } },
      { share: 5, cell: singlet.view.section },
      { share: 2, cell: { dir: "column", items: [{ share: 1, cell: gap.view.readings }, { share: 3, cell: "controls" }] } },
    ] });
};
