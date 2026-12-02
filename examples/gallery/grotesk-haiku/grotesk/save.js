// The action: the whole face as an OpenStep plist in the Glyphs format, one master, closed paths.
const num = (n) => String(Math.round(n * 10) / 10);

export function saveGlyphs(ctx) {
  const s = ctx.state;
  const family = ctx.record.name;
  const out = [];
  out.push("{");
  out.push('.appVersion = "1361";');
  out.push(".formatVersion = 2;");
  out.push(`familyName = "${family}";`);
  out.push("fontMaster = (");
  out.push("{");
  out.push("ascender = 800;");
  out.push(`capHeight = ${num(s.capHeight)};`);
  out.push("descender = -200;");
  out.push("id = m01;");
  out.push('name = "Regular";');
  out.push(`xHeight = ${num(s.xHeight)};`);
  out.push("}");
  out.push(");");
  out.push("glyphs = (");
  s.glyphs.forEach((g, gi) => {
    out.push("{");
    out.push(`glyphname = "${g.name}";`);
    out.push("layers = (");
    out.push("{");
    out.push("layerId = m01;");
    out.push(`width = ${num(g.advance)};`);
    out.push("paths = (");
    for (let c = 0; c < g.contours; c++) {
      const nodes = g.nodes.filter((n) => n.contour === c);
      out.push("{");
      out.push("closed = 1;");
      out.push("nodes = (");
      out.push(nodes.map((n) => `"${num(n.x)} ${num(n.y)} ${n.kind}"`).join(",\n"));
      out.push(");");
      out.push("}" + (c < g.contours - 1 ? "," : ""));
    }
    out.push(");");
    out.push("}");
    out.push(");");
    out.push(`unicode = ${g.unicode};`);
    out.push("}" + (gi < s.glyphs.length - 1 ? "," : ""));
  });
  out.push(");");
  out.push("unitsPerEm = 1000;");
  out.push("versionMajor = 1;");
  out.push("versionMinor = 0;");
  out.push("}");
  const text = out.join("\n") + "\n";
  return { name: `${family}.glyphs`, type: "text/plain", bytes: new TextEncoder().encode(text) };
}
