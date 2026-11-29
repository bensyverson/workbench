import { compose } from "kit/compose";
import { tabs } from "kit/define";
import { lensbench } from "lensbench";

// The Lens Bench: one lens (the Double Gauss, f/1.4), its cross-section on the page. The two Controls
// (f-number, field half-angle) and the radius Grips are part-local: the page plays them through the
// part, so no wire is needed. The lens's Program is the Double Gauss example, written out again here,
// since a glue imports only kit/compose, kit/define and packages.
export default ($) => {
  const lens = lensbench("lens")
    .aperture(1.4)
    .fieldAngle(10)
    .film({ height: 24 })
    .surface("s1").radius(83.6).thickness(10.75).glass("642480").semi(44.5)
    .surface("s2").radius(321.0).thickness(1.65).glass("air").semi(41.0)
    .surface("s3").radius(44.8).thickness(15.55).glass("623569").semi(40.5)
    .surface("s4").radius(-1150.0).thickness(5.05).glass("576412").semi(31.0)
    .surface("s5").radius(28.3).thickness(9.45).glass("air").semi(27.5)
    .surface("s6").thickness(9.45).glass("air").semi(23.5)
    .surface("s7").radius(-38.5).thickness(5.05).glass("673322").semi(24.5)
    .surface("s8").radius(50.5).thickness(21.22).glass("642480").semi(26.0)
    .surface("s9").radius(-53.2).thickness(0.97).glass("air").semi(33.0)
    .surface("s10").radius(106.0).thickness(13.9).glass("642480").semi(33.5)
    .surface("s11").radius(-120.0).glass("air").semi(33.0)
    .stop("s6");

  return compose("lens-bench").part(lens).show(tabs(lens.view.section));
};
