// @ts-nocheck
// The font as a .glyphs file (an OpenStep plist, Glyphs 2's text format): one master, each glyph's outline as nodes.
// Reads the state's path data (M, L, C, Z in font units) and writes no network and no clock.

const unicodeOf = (name) => name.codePointAt(0).toString(16).toUpperCase().padStart(4, "0");

/** One contour's `d` as Glyphs nodes: curves are two OFFCURVE points then a CURVE; a closed path starts at its last point. */
function nodesOf(d) {
  const tokens = [...d.matchAll(/([MLCZ])([^MLCZ]*)/g)].map((m) => ({ op: m[1], n: m[2].trim() ? m[2].trim().split(/\s+/).map(Number) : [] }));
  const contours = [];
  let cur = null;
  for (const t of tokens) {
    if (t.op === "M") { cur = { start: t.n, segs: [] }; contours.push(cur); } else if (t.op !== "Z") cur.segs.push(t);
  }
  return contours.map((c) => {
    const nodes = [];
    const end = c.segs[c.segs.length - 1].n.slice(-2);
    if (end[0] !== c.start[0] || end[1] !== c.start[1]) nodes.push(`${c.start[0]} ${c.start[1]} LINE`);
    for (const s of c.segs) {
      if (s.op === "L") nodes.push(`${s.n[0]} ${s.n[1]} LINE`);
      else nodes.push(`${s.n[0]} ${s.n[1]} OFFCURVE`, `${s.n[2]} ${s.n[3]} OFFCURVE`, `${s.n[4]} ${s.n[5]} CURVE`);
    }
    return nodes;
  });
}

const glyphText = (g) => `{
glyphname = ${g.name};
layers = (
{
layerId = m01;
paths = (
${nodesOf(g.d).map((nodes) => `{\nclosed = 1;\nnodes = (\n${nodes.map((n) => `"${n}"`).join(",\n")}\n);\n}`).join(",\n")}
);
width = ${g.advance};
}
);
unicode = ${unicodeOf(g.name)};
}`;

export function exportGlyphs({ state, record }) {
  const text = `{
.appVersion = "3000";
fontMaster = (
{
ascender = ${state.capHeight};
capHeight = ${state.capHeight};
descender = -200;
id = m01;
xHeight = ${state.xHeight};
}
);
glyphs = (
${state.glyphs.map(glyphText).join(",\n")}
);
unitsPerEm = 1000;
versionMajor = 1;
versionMinor = 0;
familyName = "${record.name}";
}
`;
  return { name: `${record.name}.glyphs`, type: "text/plain", bytes: new TextEncoder().encode(text) };
}
