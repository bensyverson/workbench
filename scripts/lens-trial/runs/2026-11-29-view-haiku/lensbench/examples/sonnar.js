import { lensbench } from "../lensbench.grammar.js";

// Sonnar, f/2. L. Bertele (Zeiss Ikon), US Patent 1,998,704, Example I.
// Radii, thicknesses and air spaces are as published; the stop and the semi-diameters are derived
// (prescriptions/sonnar.json, notes). The glass codes are glasses.json's.
export default ($) =>
  lensbench("lens")
    .aperture(2)
    .fieldAngle(10)
    .film({ height: 24 })
    .surface("s1").radius(57.0).thickness(8.0).glass("619605").semi(34.5)
    .surface("s2").radius(146.3).thickness(0.4).glass("air").semi(31.5)
    .surface("s3").radius(36.2).thickness(10.0).glass("671473").semi(31.5)
    .surface("s4").radius(110.0).thickness(6.0).glass("465657").semi(25.5)
    .surface("s5").radius(-300.0).thickness(6.8).glass("689312").semi(21.5)
    .surface("s6").radius(23.7).thickness(7.5).glass("air").semi(18.0)
    .surface("s7").thickness(7.5).glass("air").semi(15.0)
    .surface("s8").radius(200.0).thickness(2.0).glass("565558").semi(16.0)
    .surface("s9").radius(30.7).thickness(12.0).glass("671473").semi(16.5)
    .surface("s10").radius(-152.64).glass("air").semi(17.0)
    .stop("s7");
