// How a wavelength looks on a screen: a piecewise-linear approximation of the visible spectrum, linear RGB in 0..1.
export function rgbOf(nm) {
  let r = 0, g = 0, b = 0;
  if (nm < 440) { r = (440 - nm) / 60; b = 1; }
  else if (nm < 490) { g = (nm - 440) / 50; b = 1; }
  else if (nm < 510) { g = 1; b = (510 - nm) / 20; }
  else if (nm < 580) { r = (nm - 510) / 70; g = 1; }
  else if (nm < 645) { r = 1; g = (645 - nm) / 65; }
  else { r = 1; }
  // The eye fades at both ends; kept above a half so a lit cell stays visible.
  const fade = nm < 420 ? 0.5 + 0.5 * (nm - 380) / 40 : nm > 700 ? 0.5 + 0.5 * (780 - nm) / 80 : 1;
  return [r * fade, g * fade, b * fade];
}
