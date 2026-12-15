// Generates the measurement files in this folder from the examples, verbatim where they carry
// view code. Run from the worktree root: `node scripts/view-timing/gen.mjs`.
//
// The examples are products; this script never writes to them. Each measurement file is a
// single-file Program: the example's package module copied with `export ` dropped (a file that
// is not part of a package refuses it, A054) — data-desk's package is several files, so all of
// them inline, in the manifest's order — plus zero-argument fixture functions so
// `wb bench run <file> ui:<entry> fixtureState <program> fixtureView` can call the real view
// the way the page calls it. The fixtures add state and View values; no view code changes.

import { readFileSync, writeFileSync, mkdirSync, cpSync, rmSync } from "node:fs";

const root = new URL("../..", import.meta.url).pathname;
const wt = (p) => root + p;

// ---- reaction ----
{
  const src = readFileSync(wt("examples/reaction-diffusion/packages/reaction/reaction.bench"), "utf8");
  const program = readFileSync(wt("examples/reaction-diffusion/reaction.bench"), "utf8");
  const fixtures = `
// ---- measurement fixtures (added by scripts/view-timing/gen.mjs; not part of the example) ----

/// A function that does nothing, so a row can subtract the file's fixed cost (start, parse,
/// check, and this file's let initializations, which run on every call).
fn noop() -> int { return 0 }

/// The state the page holds a frame in: the dish sown and its picture made, as \`init\` leaves it.
fn fixtureState() -> State {
  var st = State()
  sow(&st, dish)
  picture(&st)
  return st
}

fn fixtureView() -> View { return View(time: 0, paused: false, live: true, extent: none) }

/// The per-pixel coloring alone, on the fixed seeded state: one view frame's picture work.
fn colorWork() -> Bytes {
  var st = SEED_STATE
  picture(&st)
  return st.px
}

/// The same loop, but the picture is kept as a checksum instead of returned: the run's own work
/// without the 4-n bytes of answer the engines carry back, for clean slopes.
fn colorSum(n: int) -> int {
  var st = if n <= CELLS { SEED_STATE } else { BIG_STATE }
  var total = 0
  for i in 0 ..< n {
    let b = st.v[i]
    let shade = max(0, min(255, int(floor(b * 650.0))))
    total = (total + int(PALETTE[shade] / 65536) + shade + i % 7) % 1000003
  }
  return total
}

/// The same loop over \`n\` cells, for calibration: the dish-sized state at 256, and BIG_STATE
/// at 512, both sown with a fixed varied pattern so the reads see the same shapes of value.
fn colorN(n: int) -> Bytes {
  var st = if n <= CELLS { SEED_STATE } else { BIG_STATE }
  var px = Bytes(count: n * 4)
  for i in 0 ..< n {
    let b = st.v[i]
    px.setU32le(i * 4, PALETTE[max(0, min(255, int(floor(b * 650.0))))])
  }
  return px
}

let SEED_STATE: State = seedState()
let BIG_STATE: State = seedBig()

fn seedState() -> State {
  var st = State()
  sow(&st, dish)
  return st
}

fn seedBig() -> State {
  var st = State()
  for i in 0 ..< 262144 {
    st.u.push(1.0)
    st.v.push(f32(f64(i % 977) / 977.0))
  }
  return st
}

/// The \`culture\` view's body with the gesture wiring (the \`paints\` Control's \`send\`/\`drag\`)
/// left out: the part of the view that could lower, if Control references ever did.
fn cultureWork(st: State, p: Reaction) -> Node {
  var kids: [Node] = []
  kids.push(image(SIDE, SIDE, st.px))
  var dishAttrs: [Node] = []
  kids.push(el(.rect, .(key: "dish", x: 0.0, y: 0.0, width: 256.0, height: 256.0, fill: .rgb(r: 0.0, g: 0.0, b: 0.0, a: 0.0)), dishAttrs))
  return el(.svg, .(), kids)
}

/// One call of \`cultureWork\` over the fixed state, with no arguments to pass.
fn cultureWorkCall() -> Node {
  return cultureWork(SEED_STATE, dish)
}

/// The same body with the gesture wiring in, as the example writes it: a Control reference.
fn cultureCtl(st: State, p: Reaction) -> Node {
  var kids: [Node] = []
  kids.push(image(SIDE, SIDE, st.px))
  var dishAttrs: [Node] = []
  kids.push(el(.rect, .(key: "dish", x: 0.0, y: 0.0, width: 256.0, height: 256.0, fill: .rgb(r: 0.0, g: 0.0, b: 0.0, a: 0.0), on: send(paints, Paint(phase: .commit)), drag: drag(paints, Paint())), dishAttrs))
  return el(.svg, .(), kids)
}
`;
  // `export` becomes `pub` (the fix A054 itself gives), the module is followed by the example's
  // program file, and the fixtures come last.
  const text =
    src.replace(/^export /gm, "pub ") +
    "\n" +
    program.replace(/^use reaction .*$/m, "").replace(/^bench 1\n/, "") +
    fixtures;
  mkdirSync(wt("scripts/view-timing/reaction"), { recursive: true });
  writeFileSync(wt("scripts/view-timing/reaction/measure.bench"), text);
  rmSync(wt("scripts/view-timing/reaction/packages"), { recursive: true, force: true });
  cpSync(wt("examples/reaction-diffusion/packages/reaction"), wt("scripts/view-timing/reaction/packages/reaction"), { recursive: true });
}

// ---- data desk ----
{
  // The package is several files and measure.bench is one file, so every module inlines, in the
  // manifest's order: each file's `bench 1` and its `use "..."` go, and the external uses (csv,
  // view, host) merge into one line per package at the top, as E016 wants. Every name the package
  // declares is in scope, so the program's `use datadesk` goes too. `o.clamped()` in `box` stays:
  // it is the example's code, and whether it lowers is part of what this measures.
  const pkg = wt("examples/data-desk/packages/datadesk");
  const modules = JSON.parse(readFileSync(pkg + "/wb-package.json", "utf8")).modules.filter((m) => m.endsWith(".bench"));
  const program = readFileSync(wt("examples/data-desk/roastery.bench"), "utf8");
  const orders = readFileSync(pkg + "/data/orders.csv", "utf8");
  const shops = readFileSync(pkg + "/data/shops.csv", "utf8");
  const esc = (s) => s.replace(/\\/g, "\\\\").replace(/"/g, "\\\"").replace(/\n/g, "\\n");
  const external = new Map();
  const bodies = [];
  for (const m of modules) {
    let text = readFileSync(pkg + "/" + m, "utf8").replace(/^export /gm, "pub ").replace(/^bench 1\n/, "");
    text = text.replace(/^use "[^"]+" \{[^}]*\}\n/gm, "");
    text = text.replace(/^use ([A-Za-z][A-Za-z0-9]*) \{([^}]*)\}\n/gm, (_, name, list) => {
      const names = external.get(name) ?? new Set();
      for (const n of list.split(",").map((s) => s.trim()).filter(Boolean)) names.add(n);
      external.set(name, names);
      return "";
    });
    bodies.push(text.trim());
  }
  const uses = [...external].map(([name, names]) => `use ${name} { ${[...names].join(", ")} }`).join("\n");
  const inlined = uses + "\n\n" + bodies.join("\n\n");
  const roastery = program.replace(/^use datadesk .*$/m, "").replace(/^bench 1\n/, "");
  const fixtures = `
// ---- measurement fixtures (added by scripts/view-timing/gen.mjs; not part of the example) ----

/// A function that does nothing, so a row can subtract the file's fixed cost (start, parse,
/// check, and this file's let initializations, which run on every call).
fn noop() -> int { return 0 }

let ORDERS_CSV: String = "${esc(orders)}"
let SHOPS_CSV: String = "${esc(shops)}"

/// The state \`init\` leaves with the sample data: each source's file read as the Program names it.
fn fixtureState() -> State {
  var st = State()
  for s in roastery.source.keys {
    let sb = roastery.source[s]
    let content = if String(sb.input) == "orders" { ORDERS_CSV } else { SHOPS_CSV }
    st.shipped[s] = readRaw(String(sb.input), content) ?? Raw()
  }
  return st
}

fn fixtureView() -> View { return View(time: 0, paused: false, live: true, extent: none) }

/// The dashboard's data pipeline alone, as one function: the same two \`compute\` calls
/// \`dashboard\` makes, over the same state, kept as a number instead of nodes.
fn deskCompute() -> String {
  let st = fixtureState()
  let chosen = st.chosen.get(0)
  let inputs = raws(st)
  let wanted = roastery.chart.values.map((c) => c.table) + roastery.tile.values.map((c) => c.table)
  let narrow = compute(roastery.source, roastery.table, cutOf(roastery), inputs, chosen, wanted)
  let whole = if chosen == none { narrow } else { compute(roastery.source, roastery.table, cutOf(roastery), inputs, none, wanted) }
  var out = 0.0
  for n in roastery.tile.keys {
    let tl = roastery.tile[n]
    out += total(narrow.frames[tl.table] ?? Frame(), tl.of) + total(whole.frames[tl.table] ?? Frame(), tl.of)
  }
  return "{out}"
}

/// The same over only the first \`n\` order rows, for calibration.
fn deskComputeN(n: int) -> String {
  var st = State()
  let head: [String] = ORDERS_CSV.split("\\n").slice(0, n + 1)
  st.shipped[orderFile0()] = readRaw("orders.csv", head.join("\\n")) ?? Raw()
  st.shipped[shopFile0()] = readRaw("shops.csv", SHOPS_CSV) ?? Raw()
  let inputs = raws(st)
  let wanted = roastery.chart.values.map((c) => c.table) + roastery.tile.values.map((c) => c.table)
  let narrow = compute(roastery.source, roastery.table, cutOf(roastery), inputs, st.chosen.get(0), wanted)
  let whole = compute(roastery.source, roastery.table, cutOf(roastery), inputs, none, wanted)
  var out = 0.0
  for n2 in roastery.tile.keys {
    let tl = roastery.tile[n2]
    out += total(narrow.frames[tl.table] ?? Frame(), tl.of) + total(whole.frames[tl.table] ?? Frame(), tl.of)
  }
  return "{out}"
}

fn orderFile0() -> Src { return roastery.source.keys[0] }
fn shopFile0() -> Src { return roastery.source.keys[1] }

/// The dashboard's node tree with every gesture attribute (\`pick\`, \`send\`, \`drop\` and the
/// \`lines\`/\`bars\` helpers' click rectangles and key buttons) left out: the closest stand-in
/// for the DOM-building that could lower, if Control references ever did.
fn deskNodes() -> Node {
  let st = fixtureState()
  let chosen = st.chosen.get(0)
  let inputs = raws(st)
  let wanted = roastery.chart.values.map((c) => c.table) + roastery.tile.values.map((c) => c.table)
  let narrow = compute(roastery.source, roastery.table, cutOf(roastery), inputs, chosen, wanted)
  let whole = if chosen == none { narrow } else { compute(roastery.source, roastery.table, cutOf(roastery), inputs, none, wanted) }
  var head: [Node] = []
  for n in roastery.tile.keys {
    let tl = roastery.tile[n]
    let now = total(narrow.frames[tl.table] ?? Frame(), tl.of)
    let all = total(whole.frames[tl.table] ?? Frame(), tl.of)
    let share = if chosen == none || all == 0.0 { "" } else { "{100.0 * now / all:.0}% of {amount(all)}" }
    head.push(el(.div, .(key: "{n}", style: "border:1px solid #ddd;border-radius:8px;padding:2px 12px;display:flex;gap:8px;align-items:baseline"), [
      el(.span, .(style: "color:#666;font-size:12px"), [text(tl.title)]),
      el(.span, .(style: "font-size:19px;font-weight:700"), [text(amount(now))]),
      el(.span, .(style: "color:#666;font-size:12px;display:inline-block;width:96px"), [text(share)]),
    ]))
  }
  var cards: [Node] = []
  for n in roastery.chart.keys {
    let ch = roastery.chart[n]
    let owns = chosen != none && (chosen.col == ch.x || (ch.color != none && chosen.col == ch.color))
    let f = (if owns { whole.frames[ch.table] } else { narrow.frames[ch.table] }) ?? Frame()
    let body = match ch.mark {
      .line => linesPlain(f, ch, chosen)
      .bar => barsPlain(f, ch, chosen, (whole.frames[ch.table] ?? Frame()).rows.count)
    }
    cards.push(chartCard("{n}", ch.title, body))
  }
  var bar: [Node] = []
  bar.push(el(.span, .(key: "hint", color: .ink(of: .dim), style: "font-size:12px"), [text("or drop one here · click to filter")]))
  if st.notice != "" { bar.push(el(.p, .(key: "notice", style: "color:#a40;margin:4px 0"), [text(st.notice)])) }
  var kids: [Node] = [
    el(.div, .(key: "tiles", style: "display:flex;gap:10px;margin-bottom:6px;flex-wrap:wrap;align-items:center"), head),
    el(.div, .(key: "bar", style: "display:flex;gap:10px;margin-bottom:6px;align-items:center;height:30px;white-space:nowrap;overflow:hidden"), bar),
  ]
  kids.push(el(.div, .(key: "cards", style: "display:flex;gap:10px;flex-wrap:wrap;align-items:flex-start"), cards))
  return el(.div, .(style: "padding:10px;font-family:sans-serif;min-height:100%;box-sizing:border-box"), kids)
}

/// \`lines\` without its click rectangles and key buttons.
fn linesPlain(f: Frame, ch: ChartSpec, chosen: Choice?) -> Node {
  var xs: [String] = []
  var series: [String] = []
  var places = [String: int]()
  var points = [String: [(int, f64)]]()
  var most = 0.0
  for row in f.rows {
    let xv = shown(row, ch.x)
    let y = row[ch.y] ?? 0.0
    let key = if ch.color != none { shown(row, ch.color) } else { "{ch.y}" }
    if places[xv] == none {
      places[xv] = xs.count
      xs.push(xv)
    }
    if !series.contains(key) { series.push(key) }
    points[key, default: []].push((places[xv] ?? 0, y))
    most = max(most, y)
  }
  let top = niceTop(most)
  let left = 44.0
  let right = CHART_W - 8.0
  let base = CHART_H - 20.0
  let step = (right - left) / max(1.0, f64(xs.count - 1))
  var marks: [Node] = []
  for k in 0 ..< 5 {
    let v = top * f64(k) / 4.0
    let y = base - (base - 8.0) * f64(k) / 4.0
    marks.push(el(.line, .(x1: left, y1: y, x2: right, y2: y, stroke: .ink(of: .hair), strokeWidth: 1.0), []))
    marks.push(label(2.0, y + 4.0, amount(floor(v)), .ink(of: .dim)))
  }
  let every = max(1, xs.count / 6)
  for (i, x) in xs.indexed() {
    let at = left + step * f64(i)
    if i % every == 0 { marks.push(label(at - 18.0, CHART_H - 5.0, x, .ink(of: .dim))) }
  }
  for (n, key) in series.indexed() {
    let all = (points[key] ?? []).sorted((a, b) => a.0 < b.0)
    var path: [vec2] = []
    for (i, y) in all { path.push(vec2(left + step * f64(i), base - (base - 8.0) * y / top)) }
    let o = if ch.color != none { bright(chosen, ch.color, key) } else { 1.0 }
    marks.push(el(.polyline, .(points: path, stroke: tint(n), strokeWidth: 2.0, fill: .noPaint, opacity: o.clamped()), []))
    for pt in path {
      marks.push(el(.circle, .(cx: pt.x, cy: pt.y, r: 2.5, fill: tint(n), opacity: o.clamped()), []))
    }
  }
  return el(.div, .(), [el(.svg, .(width: CHART_W, height: CHART_H), marks)])
}

/// \`bars\` without its click rectangles and key buttons.
fn barsPlain(f: Frame, ch: ChartSpec, chosen: Choice?, room: int) -> Node {
  let rows = f.rows.slice(0, min(14, f.rows.count))
  var most = 0.0
  for row in rows { most = max(most, row[ch.y] ?? 0.0) }
  let most_rows = max(rows.count, min(14, room))
  let tall = if most_rows > 9 { 14.0 } else { 18.0 }
  let left = 118.0
  var marks: [Node] = []
  var seen: [String] = []
  for (i, row) in rows.indexed() {
    let x = shown(row, ch.x)
    let y = row[ch.y] ?? 0.0
    let w = if most <= 0.0 { 0.0 } else { (CHART_W - left - 52.0) * max(0.0, y) / most }
    let top = f64(i) * tall
    let key = if ch.color != none { shown(row, ch.color) } else { "" }
    if !seen.contains(key) { seen.push(key) }
    let o = bright(chosen, ch.x, x) * (if ch.color != none { bright(chosen, ch.color, key) } else { 1.0 })
    marks.push(label(2.0, top + tall - 5.0, if x.units.count > 18 { x.slice(0, 17) + "…" } else { x }, .ink(of: .ink)))
    marks.push(box(left, top + 2.0, w, tall - 4.0, tint(seen.indexOf(key) ?? 0), o))
    marks.push(label(left + w + 5.0, top + tall - 5.0, amount(y), .ink(of: .dim)))
  }
  return el(.div, .(), [el(.svg, .(width: CHART_W, height: max(tall, tall * f64(most_rows))), marks)])
}
`;
  const text = "bench 1\n" + inlined + "\n" + roastery + fixtures;
  mkdirSync(wt("scripts/view-timing/datadesk"), { recursive: true });
  writeFileSync(wt("scripts/view-timing/datadesk/measure.bench"), text);
  // The module declares `file csvFiles = "data/*.csv"`, and starting the Program lists that glob,
  // so the sample data sits beside the measurement file too.
  rmSync(wt("scripts/view-timing/datadesk/data"), { recursive: true, force: true });
  cpSync(wt("examples/data-desk/packages/datadesk/data"), wt("scripts/view-timing/datadesk/data"), { recursive: true });
}

console.log("generated reaction/measure.bench and datadesk/measure.bench");