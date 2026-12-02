# Lens Bench: what a person experimenting with sequential lens design expects

Written before the build, from the domain (a sequential, rotationally symmetric lens drawn surface by surface, as in a patent table), not from the earlier sketch. Each item is checkable; the REPORT says met, partly or not met.

## Change the design
1. Drag a handle on each surface to change its radius; the Program's text follows on release.
2. Drag a handle to change each air gap or element thickness.
3. Drag a handle to change each surface's semi-diameter (clear aperture).
4. Type any surface number (radius, thickness, semi-diameter) in a prescription table, and choose each element's glass from a catalog list that shows nd and vd. The catalog has at least 25 real optical glasses.
5. Set the working f-number (the stop opens or closes); when the lens cannot open that far, the page says so and says how far it does open.
6. Set the sensor: standard formats (full frame, APS-C, Micro Four Thirds, 1 inch, medium format) by one click, or any diagonal; the field of view follows.
7. Set the object distance from close focus to infinity; the image plane and the magnification follow.
8. Choose one wavelength (d) or three (F, d, C) so chromatic aberration shows.
9. Move the focus plane by hand, and jump to the best focus (least spot size over the field).

## See the design
10. A cross-section: elements shaded by index, the stop at its current opening, the image plane with the sensor's height, and ray fans for three field points, with blocked (vignetted) rays dashed.
11. Readouts: EFL, BFL, total track, entrance pupil, working f-number (effective at close focus), field of view (diagonal, horizontal, vertical), magnification, vignetting, and axial color.
12. A transverse ray fan, tangential and sagittal, for a chosen field point, one curve per wavelength.
13. Spot diagrams at three field points, with RMS and geometric radius and the Airy disk for scale.
14. MTF against spatial frequency for three field points, tangential and sagittal, with the diffraction limit, and a choice of frequency range.
15. Longitudinal spherical aberration against pupil height, one curve per wavelength.
16. Field curvature (tangential and sagittal) and distortion, against field.
17. Every plot has titled, unit-labeled axes, so a newcomer can tell what it shows.

## Start from something known
18. At least five starting designs: a singlet, an achromat, a Cooke triplet, a Sonnar and a double Gauss. Each is the Program text a person edits.

## Improve and keep
19. An optimizer with ranked priorities (spot size, holding the focal length, compactness): it proposes new radii and applies them as one undoable edit.
20. Export the prescription as a file a tool accepts (CSV, and a Zemax-style .zmx).

## Errors and edges
21. A bad design never crashes the page: an unknown glass, surfaces that cross, a sphere that cannot reach its edge, a ray lost by total internal reflection, a diverging or afocal system each say what is wrong, where.
22. A mistake in the Program text (no stop, a missing thickness, a missing param, a stop that is not flat, too many surfaces) is refused with a message and a fix.
