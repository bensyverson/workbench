// Goldens for the three Bench ports under crates/bench-eval/tests/ports/: the JS originals (Lens Bench's optics,
// the playground's PEG runner and calculator evaluator) run over a seeded corpus, and their answers written for
// crates/bench-eval/tests/it/ports.rs. Numbers are the originals' own (stock V8 Math), written as text so that -0, NaN and
// every bit survive; the Rust side compares floats within a tolerance and everything discrete exactly.
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { random } from "../bench-port/checker/random.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const lens = join(root, "examples/gallery/lens-bench/lensbench");
const play = join(root, "examples/gallery/playground/langplay");

/** One number as the golden writes it. */
const num = (/** @type {number} */ x) => (Number.isNaN(x) ? "nan" : x === Infinity ? "inf" : x === -Infinity ? "-inf" : Object.is(x, -0) ? "-0" : String(x));
/** A flat list of numbers (and booleans, as 0 or 1) as one text. */
const flat = (/** @type {(number|boolean)[]} */ xs) => xs.map((x) => num(Number(x))).join(" ");

// ---------------------------------------------------------------- optics

async function opticsGolden() {
  const g = await import(join(lens, "optics/geometry.js"));
  const p = await import(join(lens, "optics/paraxial.js"));
  const t = await import(join(lens, "optics/trace.js"));
  const s = await import(join(lens, "optics/setup.js"));
  const catalogText = readFileSync(join(lens, "glasses.csv"), "utf8");
  const catalog = g.parseCatalog(catalogText);
  const codes = Object.keys(catalog);

  /** The lens files' prescriptions and params. */
  const lenses = [];
  for (const f of ["singlet", "achromat", "triplet", "sonnar", "double-gauss", "close-up"]) {
    const src = readFileSync(join(lens, "examples", `${f}.js`), "utf8");
    const surfaces = [...src.matchAll(/\.surface\((\{.*\})\)/g)].map((m) => new Function(`return (${m[1]})`)());
    const params = Object.fromEntries([...src.matchAll(/\.param\("(\w+)", \{ value: ([\d.e]+)/g)].map((m) => [m[1], Number(m[2])]));
    lenses.push({ name: f, surfaces, params });
  }
  // Edge prescriptions: an unknown glass, no stop, a radius smaller than its semi-diameter, crossing surfaces, a missing t and stop.
  lenses.push({ name: "bad-glass", params: { sensor: 21.64, fnumber: 5.6, objdist: 1000000 }, surfaces: [
    { radius: 0, t: 8, glass: "air", size: 12, stop: true }, { radius: 44.8, t: 6, glass: "999999", size: 14 }, { radius: -44.8, glass: "517642", size: 14 }, { radius: -800, glass: "air", size: 14 }] });
  lenses.push({ name: "no-stop", params: { sensor: 21.64, fnumber: 5.6, objdist: 1000000 }, surfaces: [
    { radius: 104, t: 6, glass: "517642", size: 14 }, { radius: -104, glass: "air", size: 14 }] });
  lenses.push({ name: "problems", params: { sensor: 21.64, fnumber: 5.6, objdist: 1000000 }, surfaces: [
    { radius: 10, t: 0.01, glass: "517642", size: 14, stop: true }, { radius: -300, t: 2, glass: "air", size: 20 }, { radius: 50, glass: "air", size: 30 }] });

  const flatSys = (/** @type {any} */ sys) => sys.surf.map((/** @type {any} */ x) => [x.z, x.r, x.c, x.semi, ...x.n, x.nd, x.vd, x.stop, x.t]);
  /** @type {Record<string, any>} */
  const out = {
    catalogText,
    catalog: codes.map((c) => [c, catalog[c].name, num(catalog[c].nd), num(catalog[c].vd)]),
    codeIndex: [...codes, "517642", "000000", "5", "", "abcdef"].map((c) => {
      const r = g.codeIndex(c);
      return { code: c, want: flat([r.nd, r.vd]) };
    }),
    indices: [[1.5168, 64.17], [1.9, 20], [1, 1], [1.4, 100]].map(([nd, vd]) => ({ nd, vd, want: flat(g.indices(nd, vd)) })),
    sag: [],
    lenses: [],
    firstOrder: [],
    raw: [],
    aimed: [],
    systems: /** @type {Record<string, unknown>} */ ({}),
  };
  for (const r of [0, 50, -50, 3.5, -3.5, 1e3, -1e3, 20.5]) {
    for (const y of [0, 1, 10, 3.5, 49.999, 50, 60, 0.001]) out.sag.push({ r, y, want: num(g.sag(r, y)) });
  }
  const rng = random(20261204);
  for (const L of lenses) {
    const sys = g.buildSystem(L.surfaces, catalog);
    const problems = g.geometryProblems(L.surfaces);
    const entry = { name: L.name, surfaces: L.surfaces, problems: problems.map((/** @type {any} */ x) => [x.index, x.message]), stopI: sys.stopI, errors: sys.errors, surf: flat(flatSys(sys).flat()), glass: sys.surf.map((/** @type {any} */ x) => x.glass) };
    out.lenses.push(entry);
    if (sys.stopI < 0) continue;
    for (const objdist of [1e6, 1000]) {
      const S = s.setup(sys, { ...L.params, objdist }, 0);
      if (!S.ok) continue;
      const sysKey = `${L.name}@${objdist}`;
      out.systems[sysKey] = { surf: sys.surf, stopI: sys.stopI, errors: sys.errors, rs: sys.rs };
      for (const od of [0, objdist === 1e6 ? 0 : objdist]) {
        const fo = p.firstOrder(sys, od);
        out.firstOrder.push({ lens: L.name, objDist: od, sys: sysKey, want: flat([fo.ok, fo.efl, ...fo.imgZ, ...fo.infZ, fo.ys, fo.mag, fo.lastZ]) });
      }
      // Aimed rays: three field points, three wavelengths, a 19-point pupil (finite objects: the d line only).
      const pupil = s.pupilGrid(2);
      for (const f of [0, 0.7, 1]) {
        const cfg = S.cfg(f);
        for (const w of objdist === 1e6 ? [0, 1, 2] : [1]) {
          for (const [px, py] of pupil) {
            const r = t.aimedRay(sys, w, cfg, px, py);
            out.aimed.push({ lens: L.name, sys: sysKey, cfg, w, px, py, want: flatTrace(t, r, S.zImg), zImg: S.zImg });
          }
        }
      }
      if (objdist === 1e6) {
        // Raw rays: random launch points and directions, some clipped at an early surface, some not.
        const semi = sys.surf[0].semi;
        for (let i = 0; i < 170; i++) {
          const ang = (/** @type {number} */ a) => Math.sin(rng.between(-a, a));
          const dx = ang(0.35), dy = ang(0.35);
          const dz = Math.sqrt(1 - dx * dx - dy * dy);
          const ray = { x: rng.between(-0.9, 0.9) * semi, y: rng.between(-0.9, 0.9) * semi, z: -12, dx, dy, dz };
          const w = rng.int(0, 2);
          const upTo = rng.chance(0.3) ? rng.int(0, sys.surf.length - 1) : -1;
          const noClip = rng.chance(0.3);
          out.raw.push({ lens: L.name, sys: sysKey, w, ray: [ray.x, ray.y, ray.z, ray.dx, ray.dy, ray.dz], upTo, noClip, want: flatTrace(t, t.traceRay(sys, w, ray, upTo, noClip), 0) });
        }
      }
    }
  }
  return out;
}

/** A trace result as numbers: kind (-1 none, 0 missed, 1 reflected, 2 blocked, 3 through), at (or -1), the final ray, the points, then atPlane. */
function flatTrace(/** @type {any} */ t, /** @type {any} */ r, /** @type {number} */ zPlane) {
  if (r === null) return flat([-1]);
  const kind = !r.ok && !r.blocked ? 0 : !r.ok ? 1 : r.blocked ? 2 : 3;
  const xs = [kind, r.at ?? -1];
  if (kind === 3) xs.push(r.x, r.y, r.z, r.dx, r.dy, r.dz, ...t.atPlane(r, zPlane));
  xs.push(r.pts.length, ...r.pts.flat());
  return flat(xs);
}

// ---------------------------------------------------------------- PEG and calculator

/** A JS grammar expression as the port's `Expr` union, in JSON. */
/** @returns {any} */
function exprJson(/** @type {any} */ e) {
  switch (e.k) {
    case "lit": return { case: "lit", s: e.s };
    case "cls": return { case: "cls", r: e.r.map((/** @type {[string, string]} */ [a, b]) => [a.codePointAt(0), b.codePointAt(0)]), neg: e.neg, src: e.src };
    case "any": return { case: "any" };
    case "ref": return { case: "ref", n: e.n };
    case "seq": case "alt": return { case: e.k, a: e.a.map((/** @type {any} */ x) => exprJson(x)) };
    case "rep": return { case: "rep", e: exprJson(e.e), min: e.min, max: e.max === Infinity ? null : e.max };
    default: return { case: e.k, e: exprJson(e.e) };
  }
}

export async function pegAndCalcGoldens() {
  const { parseGrammar } = await import(join(play, "peg-grammar.js"));
  const { runParse, lineCol } = await import(join(play, "peg-run.js"));
  const { evaluateCalc } = await import(join(play, "eval-calc.js"));
  const langs = JSON.parse(readFileSync(join(play, "data/languages.json"), "utf8")).languages;
  const grammars = /** @type {Record<string, string>} */ ({});
  for (const l of langs) grammars[l.id] = readFileSync(join(play, "data", `${l.id}.peg`), "utf8");
  grammars.tiny = 'S = "a" [\\t ]* "b" / "a" "c"\n';
  grammars.wide = 'S = (Word _)* !.\nWord = [a-z]+ / "\u{1F600}" / [é-ÿ]\n_ = " "*\n';
  grammars.many = "S = A / B / C / D / E / F / G / H / I / J / K / L\nA = 'a'\nB = 'b'\nC = 'c'\nD = 'd'\nE = 'e'\nF = 'f'\nG = 'g'\nH = 'h'\nI = 'i'\nJ = 'j'\nK = 'k'\nL = 'l'\n";

  // Cases: every sample, cuts of each at a few places, and odd texts.
  /** @type {{ grammar: string, text: string, budget: number }[]} */
  const cases = [];
  for (const l of langs) {
    for (const sm of l.samples) {
      cases.push({ grammar: l.id, text: sm.source, budget: 3000000 });
      for (const frac of [0.3, 0.7]) cases.push({ grammar: l.id, text: sm.source.slice(0, Math.floor(sm.source.length * frac)), budget: 3000000 });
      cases.push({ grammar: l.id, text: sm.source, budget: 150 });
    }
  }
  const odd = [
    ["tiny", "ab"], ["tiny", "a \t b"], ["tiny", "ax"], ["tiny", ""], ["tiny", "a\r\nb"], ["tiny", "\n\n  a\tx"], ["tiny", "a b\n"],
    ["wide", "abc 😀 def"], ["wide", "abc 😀 DEF"], ["wide", "😀😀x"], ["wide", "é"], ["wide", "a\u{1F600}\n\u{1F600}\u{1F600}Q"],
    ["many", "z"], ["many", ""], ["calc", "1 +"], ["calc", "let = 3"], ["calc", "1\r\n+ x\t$"],
  ];
  for (const [grammar, text] of odd) cases.push({ grammar, text, budget: 3000000 }, { grammar, text, budget: 5 });

  const peg = [];
  const seen = new Set();
  for (const c of cases) {
    const gr = parseGrammar(grammars[c.grammar]);
    if (!gr.ok) throw new Error(`grammar ${c.grammar}: ${JSON.stringify(gr.problems)}`);
    const res = runParse(gr, c.text, c.budget);
    const grammarJson = { start: gr.start, rules: Object.fromEntries([...gr.rules].map((/** @type {[string, any]} */ [k, r]) => [k, { line: r.line, e: exprJson(r.body) }])) };
    const stats = res.stats.map((/** @type {any} */ x) => ({ rule: x.rule, line: x.line, calls: x.calls, hits: x.hits, matches: x.matches }));
    /** @type {any} */
    const want = { steps: res.steps, memoHits: res.memoHits, stats };
    if (res.gaveUp) want.gaveUp = res.gaveUp;
    else if (res.parsed) want.tree = res.tree;
    else {
      Object.assign(want, { index: res.index, message: res.message, expected: res.expected, found: res.found });
      // What analyze writes for a parse error.
      const at = lineCol(c.text, res.index);
      const lineStart = c.text.lastIndexOf("\n", res.index - 1) + 1;
      const lineText = c.text.split("\n")[at.line - 1] ?? "";
      want.analysis = { errorLine: at.line, errorColumn: at.column, errorLineText: lineText.replace(/\r$/, ""), errorCaret: c.text.slice(lineStart, res.index).replace(/[^\t]/g, " ") + "^" };
    }
    const first = !seen.has(c.grammar);
    seen.add(c.grammar);
    peg.push({ grammar: c.grammar, text: c.text, budget: c.budget, g: first ? grammarJson : undefined, want });
  }

  // The calculator: every sample, programs for each message, and hand-built trees.
  const calcGrammar = parseGrammar(grammars.calc);
  const programs = langs.find((/** @type {any} */ l) => l.id === "calc").samples.map((/** @type {any} */ x) => x.source);
  programs.push(
    "1 + 2 * 3 - 4 / 8", "2 ^ 0.5", "2 ^ -1", "(-8) ^ (1 / 3)", "0 * -1", "-0", "-0 + 0", "10 ^ 400", "1 / 3", "0.1 + 0.2", "10 ^ 21", "10 ^ 22 / 7", "0.0000001", "123456789 * 1000000000000",
    "5 / 0", "x", "let a = 1\na b", "sqrt", "let s = 2\ns(3)", "fn f(x) = x\nf", "fn f(x) = x\nf(1, 2)", "fn f(x, y) = x\nf(1)", "fn f() = 1\nf(1)", "fn f() = 1\nf()",
    "min(1)", "max(1, 2, 3, 0.5)", "min(4, 2, 8)", "sqrt(1, 2)", "sqrt(16) + sqrt(2)", "sqrt(-1)", "nope(2)", "let y = 1\nlet y = y + 1\ny", "let q = 3",
    "fn f(x) = x\n", "fn f(a, a) = a\n1", "fn f(x) = f(x)\nf(1)", "fn f(x) = x + 1\nfn g(x) = f(x) * 2\ng(3)", "let k = 5\nfn f(x) = x + k\nlet k = 100\nf(1)",
    "fn a(x) = x + x\nfn b(x) = a(x) + a(x)\nfn c(x) = b(x) + b(x)\nfn d(x) = c(x) + c(x)\nfn e(x) = d(x) + d(x)\nfn f(x) = e(x) + e(x)\nfn g(x) = f(x) + f(x)\nfn h(x) = g(x) + g(x)\nfn i(x) = h(x) + h(x)\nfn j(x) = i(x) + i(x)\nfn k(x) = j(x) + j(x)\nfn l(x) = k(x) + k(x)\nfn m(x) = l(x) + l(x)\nfn n(x) = m(x) + m(x)\nfn o(x) = n(x) + n(x)\nfn p(x) = o(x) + o(x)\nfn q(x) = p(x) + p(x)\nfn r(x) = q(x) + q(x)\nr(1)",
    "1;2;3", "let a = 1; a + 1", "- - 3", "2 ^ 3 ^ 2", "-2 ^ 2", "2 ^ -2 ^ 2", "  7  ", "3.14159 * 2 ^ 2",
  );
  const calc = [];
  for (const text of programs) {
    const r = runParse(calcGrammar, text);
    if (!r.parsed) continue; // a parse-error sample: the PEG cases cover it
    calc.push({ text, tree: r.tree, want: calcWant(evaluateCalc(r.tree, text)) });
  }
  // Hand-built trees: odd shapes the grammar never makes, and an astral character before a node (UTF-16 indexes).
  const leaf = (/** @type {string} */ r, /** @type {number} */ s, /** @type {number} */ e, /** @type {any[]} */ k = []) => ({ r, s, e, k });
  const wrap = (/** @type {any} */ inner, /** @type {string} */ text) => {
    let n = inner;
    for (const r of ["Atom", "Power", "Unary", "Term", "Sum", "Expr", "Stmt"]) n = leaf(r, n.s, n.e, [n]);
    return leaf("Program", 0, text.length, [n]);
  };
  const hand = [
    ["", leaf("Other", 0, 0)],
    ["", leaf("Program", 0, 0)],
    ["1", leaf("Program", 0, 1, [leaf("Stmt", 0, 1, [leaf("Expr", 0, 1)])])],
    ["1", leaf("Program", 0, 1, [leaf("Stmt", 0, 1, [])])],
    ["1", leaf("Program", 0, 1, [leaf("Stmt", 0, 1, [leaf("Expr", 0, 1, [leaf("Sum", 0, 1, [leaf("Term", 0, 1, [leaf("Unary", 0, 1, [leaf("Power", 0, 1, [leaf("Weird", 0, 1)])])])])])])])],
    ["\u{1F600} 12", wrap(leaf("Number", 3, 5), "\u{1F600} 12")],
    ["\u{1F600}12", wrap(leaf("Number", 2, 4), "\u{1F600}12")],
    ["12", wrap(leaf("Number", 0, 99), "12")],
  ];
  for (const [text, tree] of hand) calc.push({ text, tree, hand: true, want: calcWant(evaluateCalc(tree, text)) });
  return { peg, calc };
}

/** The part of evaluateCalc's result the port keeps: the stack-code lines are not ported. */
function calcWant(/** @type {any} */ r) {
  return { ok: r.ok, message: r.ok ? null : r.message, value: r.ok ? r.value : null, lines: r.lines.filter((/** @type {any} */ l) => l.kind === "value").map((/** @type {any} */ l) => l.text) };
}

/** The default 3,000,000-step budget running out on a long text: slow in an interpreter, so its test is a prerelease one. */
async function pegBigGolden() {
  const { parseGrammar } = await import(join(play, "peg-grammar.js"));
  const { runParse } = await import(join(play, "peg-run.js"));
  const grammar = 'S = Item* !.\nItem = "x"\n';
  const n = 2000000;
  const gr = parseGrammar(grammar);
  const res = runParse(gr, "x".repeat(n));
  return { grammar, n, steps: res.steps, memoHits: res.memoHits, gaveUp: res.gaveUp ?? null, stats: res.stats };
}

export async function benchPortsGoldens() {
  const { peg, calc } = await pegAndCalcGoldens();
  return {
    "crates/bench-eval/tests/golden/ports-optics.json": await opticsGolden(),
    "crates/bench-eval/tests/golden/ports-peg.json": peg,
    "crates/bench-eval/tests/golden/ports-calc.json": calc,
    "crates/bench-eval/tests/golden/ports-peg-big.json": await pegBigGolden(),
  };
}
