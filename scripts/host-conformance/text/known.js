// Class families where a browser draws wider than the bound (README.md, "First run"). A failure in one of
// these is printed and does not fail the test; a failure anywhere else does, and `WB_TEXT_STRICT=1` fails on
// all of them. The list is the finding, not the cure: the cure is a wider bound (a crates change).
//
// Empty since the bound was widened (2026-12-12, leaf sl2aDk): color emoji and pictographs take 1.5 em,
// the glyphs a monospace face has no shape for take 2 em, the marks a font does not compose and a lone
// skin-tone modifier take their own glyph, and the CJK zero slack is pinned by a margin test. A new family
// goes here only while its finding waits for its leaf; remove it with the cure, so the suite is red by
// default for anything the bound gets wrong.

/** @type {ReadonlyMap<string, string>} */
export const KNOWN = new Map([]);
