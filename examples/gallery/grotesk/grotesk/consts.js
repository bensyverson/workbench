// Sizes shared by the Dialect (frame extents) and the runtime (layout).
export const WORD_W = 5600;
export const SPEC_W = 12000;
export const SPEC_LINES = [
  "ABCDEFGHIJKLM", "NOPQRSTUVWXYZ", "abcdefghijklm", "nopqrstuvwxyz", "0123456789 .,:!-'", "Sphinx of black quartz,", "judge my vow.",
];
export const SPEC_PITCH = 1150;
export const SPEC_FIRST = 800; // the first line's baseline, from the frame's top
export const DEFAULT_TEXT = "Hamburgefonstiv";
export const LEADING = 1.25; // line height over the span from the descender to the taller of ascender and cap height
// A page that takes the metrics cannot draw the outlines, so it draws with this CSS family at these widths.
export const STAND_IN_FAMILY = "Helvetica, Arial, sans-serif";
