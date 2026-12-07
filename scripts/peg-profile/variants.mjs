// Writes the timed PEG workload (the port plus interp-speed's driver, as time.mjs builds it), its JSON
// arguments at several sizes, and source variants that each remove one suspected cost, so a timing
// of each attributes the compiled engine's time. See README.md.
//
//   node scripts/peg-profile/variants.mjs <out dir>
//
// base: the port unchanged.
// A:    a literal is compared unit by unit, instead of bridging `slice` over the whole input's units.
// B:    `truncate` pops with `removeLast` (native), instead of bridging `slice` over a [Node].
// C:    a literal's failure text (5 bridged `replace`s and a `show`) is built only when noteFail keeps it.
// D:    the `.ref` arm (the widest) moves to its own function, so parseExpr's frame narrows.
// AB, AC, ABC, ABD: the combinations.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const out = process.argv[2];
if (!out) throw new Error("usage: node scripts/peg-profile/variants.mjs <out dir>");
mkdirSync(out, { recursive: true });

// The grammar and the text exactly as scripts/interp-speed/time.mjs builds them.
const pegGolden = JSON.parse(readFileSync(join(root, "crates/bench-eval/tests/golden/ports-peg.json"), "utf8"));
const G = pegGolden.find((c) => c.grammar === "calc").g;
function pegGrammarBench(g) {
  const ex = (e) => {
    const { case: name, ...fields } = e;
    for (const k of ["e", "a"]) if (k in fields) fields[k] = Array.isArray(fields[k]) ? fields[k].map(ex) : ex(fields[k]);
    return Object.keys(fields).length ? { [name]: fields } : name;
  };
  return { start: g.start, rules: Object.entries(g.rules).map(([n, r]) => [n, { line: r.line, e: ex(r.e) }]) };
}
const pegText = (n) =>
  Array.from({ length: n }, (_, i) => (i % 2 === 0 ? `let a${i} = ${i} + 2 * 3` : `fn f${i}(x, y) = x ^ 2 + y * ${i}`)).join("\n");
for (const n of [10, 20, 50, 100, 200, 400, 800]) writeFileSync(join(out, `args-${n}.json`), JSON.stringify([pegGrammarBench(G), pegText(n), n]));

const base =
  readFileSync(join(root, "crates/bench-eval/tests/ports/peg.bench"), "utf8") +
  readFileSync(join(root, "scripts/interp-speed/peg-driver.bench"), "utf8");

const rep = (s, a, b) => {
  if (!s.includes(a)) throw new Error(`the port no longer holds: ${a}`);
  return s.replace(a, b);
};
const A = (s) =>
  rep(
    s,
    "if c.units.slice(i, i + want.count) == want {",
    "var same = i + want.count <= c.n\n      var q = 0\n      while same && q < want.count {\n        if c.units[i + q] != want[q] {\n          same = false\n        }\n        q += 1\n      }\n      if same {",
  );
const B = (s) => rep(s, "kids = kids.slice(0, n)", "while kids.count > n {\n    let dropped = kids.removeLast()\n  }");
const C = (s) =>
  rep(s, 'noteFail(&st, i, "\\"{escapeShow(s)}\\"")', 'if st.quiet == 0 && i >= st.far {\n        noteFail(&st, i, "\\"{escapeShow(s)}\\"")\n      }');
const D = (s) => {
  const head = "    .ref(n: name) => {\n";
  const start = s.indexOf(head);
  const end = s.indexOf("    .seq(a) => {");
  if (start < 0 || end < 0) throw new Error("the port's .ref arm moved");
  const body = s.slice(start + head.length, s.lastIndexOf("    }\n", end));
  const fn = `\nfn parseRef(name: String, i: int, c: Ctx, st: inout State, kids: inout [Node]) -> int fails Stop {\n${body}}\n`;
  const call = `${head}      return try parseRef(name, i, c, &st, &kids)\n    }\n`;
  return rep(s.slice(0, start) + call + s.slice(end), "// The text at a unit index", `${fn}\n// The text at a unit index`);
};

// F: each of the `.ref` arm's three stat updates (`let x = statOf(st.stats, name)` then
// `st.stats[name] = x.with(f: x.f + 1)`, a find then a slot) is one place change through the entry,
// `st.stats[name, default: <the statOf fallback>].f += 1`: one slot, so what fusing a read and a
// write of one key would win. The fallback never runs (every rule has a stat), so the result is equal.
const F = (s) => {
  for (const [x, f] of [["before", "calls"], ["seen", "hits"], ["won", "matches"]]) {
    const re = new RegExp(`( *)let ${x} = statOf\\(st\\.stats, name\\)\\n *st\\.stats\\[name\\] = ${x}\\.with\\(${f}: ${x}\\.${f} \\+ 1\\)\\n`);
    if (!re.test(s)) throw new Error(`the port no longer holds the ${x} stat update`);
    s = s.replace(re, (_, ind) => `${ind}st.stats[name, default: Stat(rule: name, line: 0, calls: 0, hits: 0, matches: 0)].${f} += 1\n`);
  }
  return s;
};

const variants = { base, A: A(base), B: B(base), C: C(base), D: D(base), F: F(base), AB: B(A(base)), AC: C(A(base)), ABC: C(B(A(base))), ABD: D(B(A(base))) };
for (const [k, v] of Object.entries(variants)) writeFileSync(join(out, `peg-${k}.bench`), v);
console.log(`wrote ${Object.keys(variants).length} variants and 7 argument sizes to ${out}`);
