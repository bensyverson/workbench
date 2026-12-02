// The Face panel: a slider for every face-level number (its range is the Program's own, from the snapshot), the
// single- and two-storey choices, and the kerning pairs. A slider sends a param; a kern slider rewrites the Program.
const STEP = {
  xHeight: 1, capHeight: 1, ascender: 1, descender: 1, stem: 1, contrast: 0.01, roundness: 0.01, width: 0.01, slant: 0.5,
  overshoot: 0.5, serif: 0.01, bearing: 1, tracking: 1,
};
const HELP = {
  xHeight: "the height of n, o and u; every lowercase round form and shoulder follows it",
  capHeight: "the height of capitals and digits",
  ascender: "the height of b, d, f, h, k and l",
  descender: "how far g, j, p, q and y drop below the baseline (negative)",
  stem: "the thick stroke; every stem, bowl wall and diagonal follows it",
  contrast: "how much thinner the horizontal strokes are than the stems",
  roundness: "1 draws circles, 0 draws rounded squares (squircles)",
  width: "narrows or widens every glyph without thickening a stem",
  slant: "degrees of oblique, about the baseline",
  overshoot: "round forms rise above and sink below the guides by this much",
  serif: "slab feet and heads on the main stems; 0 is none",
  bearing: "space on each side of every glyph, from its drawn width",
  tracking: "space added between every pair",
};
const GROUPS = [
  ["Heights", ["xHeight", "capHeight", "ascender", "descender"]],
  ["Weight", ["stem", "contrast", "roundness"]],
  ["Shape", ["width", "slant", "serif", "overshoot"]],
  ["Spacing", ["bearing", "tracking"]],
];

const num = (v) => String(+Number(v).toFixed(3));

function dial(ui, snapshot, name) {
  const r = snapshot.ranges[name];
  const v = snapshot.params[name];
  return ui.col({ gap: 1 },
    ui.row({ gap: 8, alignItems: "center" },
      ui.text(name, { width: 84, color: "dim", maxLines: 1 }),
      ui.slider({ min: r.min, max: r.max, step: STEP[name], value: v, send: { param: name } }),
      ui.text(num(v), { width: 52, align: "end", maxLines: 1 })),
    ui.text(HELP[name], { color: "dim", wrap: true }));
}

const choice = (ui, label, name, current, options) => ui.row({ gap: 4, alignItems: "center" },
  ui.text(label, { width: 84, color: "dim", maxLines: 1 }),
  ...options.map(([text, v]) => ui.button(text, v === current ? { send: { param: name, value: v }, tone: "accent" } : { send: { param: name, value: v } })));

function group(ui, snapshot, title, names) {
  const extra = title === "Shape"
    ? [ui.piece.heading("letter forms", { note: "a and g each come in two drawings" }),
      choice(ui, "a", "aStorey", snapshot.params.aStorey, [["two-storey", 2], ["single-storey", 1]]),
      choice(ui, "g", "gStorey", snapshot.params.gStorey, [["single-storey", 1], ["two-storey", 2]])]
    : [];
  return ui.col({ gap: 6, pad: 6, scroll: true, height: "fill" },
    ui.piece.heading(title.toLowerCase(), { note: "drag a handle on the text view, or set it here" }),
    ...names.map((n) => dial(ui, snapshot, n)), ...extra);
}

function kerning(ui, s) {
  return ui.col({ gap: 4, pad: 6, scroll: true, height: "fill" },
    ui.piece.heading("kerning", { note: "units added between the pair; each pair is a .kern call in the Program" }),
    ...s.kerns.map((k, i) => ui.row({ gap: 8, alignItems: "center", key: `kern${i}` },
      ui.text(k.pair, { width: 40, bold: true, maxLines: 1 }),
      ui.slider({ min: -200, max: 100, step: 10, value: k.value, send: { edit: `arg.${s.name}.kern:0[${i}].value` } }),
      ui.text(num(k.value), { width: 44, align: "end", maxLines: 1 }))));
}

export function layout(snapshot, ui) {
  const s = snapshot.state;
  if (!s || s.glyphs.length === 0) return ui.text("no face");
  return ui.tabs({ labels: [...GROUPS.map(([t]) => t), "Kerning"] },
    ...GROUPS.map(([t, names]) => group(ui, snapshot, t, names)), kerning(ui, s));
}
