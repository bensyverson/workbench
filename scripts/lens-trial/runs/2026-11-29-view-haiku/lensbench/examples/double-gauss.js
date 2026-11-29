import { lensbench } from "../lensbench.grammar.js";

// Double Gauss (Biotar type), f/1.4. W. Merté (Carl Zeiss), US Patent 1,786,916, Example 2 (Fig. 2).
// Radii, thicknesses and air spaces are as published; the stop and the semi-diameters are derived
// (prescriptions/double-gauss.json, notes). The glass codes are glasses.json's.
export default ($) =>
  lensbench("lens")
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
