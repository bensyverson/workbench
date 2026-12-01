// @ts-nocheck
// A kit bug the build met (2026-12-01): a `while` in one helper whose body calls a recursive helper that itself has a
// `while` fails to build with L015 ("expr got 3 arguments"), L014, S101 and L007, all reported at the lambda's line.
// Drop the outer `while` in `program` (call `statement` once) and it builds. Reproduce: copy ../scaffold/p/exprlang
// beside this file as workbench.js, then `node scripts/wb/wb.js run <dir>/workbench.js`. Not a leg's input.
import { workbench, page } from "kit/workbench";
import { exprlang } from "exprlang";

function at(xs, i) { return xs[i] ?? 0; }
function atom(nodes, ps, d) {
  if (d > 5) return 0;
  ps[0] = at(ps, 0) + 1;
  nodes.push({ kind: 1, a: 0 });
  return expr(nodes, ps, d + 1) + 1;
}
function unary(nodes, ps, d) {
  return atom(nodes, ps, d);
}
function expr(nodes, ps, d) {
  let left = unary(nodes, ps, d);
  while (at(ps, 3) === 0) { ps[3] = 1; left = left + 1; }
  return left;
}
function statement(cs, nodes, ps) {
  if (fromUtf16Codes(cs, 0, 1) === "x") return 5;
  return expr(nodes, ps, 0);
}
function program(cs, nodes, ps) {
  let last = 0;
  while (at(ps, 1) === 0) {
    last = statement(cs, nodes, ps);
    ps[1] = 1;
  }
  return last;
}

export default () => {
  const lang = exprlang("sandbox")
    .run((src) => {
      const cs = src.utf16Codes();
      const nodes = [];
      nodes.push({ kind: 0, a: 0 });
      const ps = [];
      ps.push(1);
      ps.push(0);
      ps.push(0);
      ps.push(0);
      const last = program(cs, nodes, ps);
      return { parsed: true, ok: true, value: last, line: 0, column: 0, message: "" };
    });
  return workbench("playground").part(lang)
    .wire(page.out.source, lang.in.source)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 1, cell: "controls" },
      { share: 1, cell: { tabs: [lang.view.result] } },
    ] });
};
