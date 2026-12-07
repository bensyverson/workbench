// Attributes a wasm's code bytes to functions, by the name section (no twiggy needed).
// Usage: node scripts/wasm-size/wasm-size.mjs <file.wasm> [--top N] [--group DEPTH] [--diff other.wasm] [--grep RE]
import { readFileSync } from "node:fs";

function leb(b, p) {
  let r = 0, s = 0, x;
  do { x = b[p.i++]; r += (x & 0x7f) * 2 ** s; s += 7; } while (x & 0x80);
  return r;
}

export function parse(path) {
  const b = readFileSync(path);
  const p = { i: 8 };
  const sections = {};
  let imports = 0;
  const bodies = [];
  const names = new Map();
  while (p.i < b.length) {
    const id = b[p.i++];
    const len = leb(b, p);
    const end = p.i + len;
    if (id === 0) {
      const nl = leb(b, p);
      const name = b.toString("utf8", p.i, p.i + nl);
      p.i += nl;
      sections[name] = (sections[name] ?? 0) + (end - p.i);
      if (name === "name") {
        while (p.i < end) {
          const sid = b[p.i++];
          const sl = leb(b, p);
          const send = p.i + sl;
          if (sid === 1) {
            const n = leb(b, p);
            for (let k = 0; k < n; k++) {
              const idx = leb(b, p);
              const l = leb(b, p);
              names.set(idx, b.toString("utf8", p.i, p.i + l));
              p.i += l;
            }
          }
          p.i = send;
        }
      }
    } else {
      sections[`#${id}`] = len;
      if (id === 2) {
        const n = leb(b, p);
        for (let k = 0; k < n; k++) {
          let l = leb(b, p); p.i += l; l = leb(b, p); p.i += l;
          const kind = b[p.i++];
          if (kind === 0) { leb(b, p); imports++; }
          else if (kind === 1) { p.i++; const f = b[p.i++]; leb(b, p); if (f & 1) leb(b, p); }
          else if (kind === 2) { const f = b[p.i++]; leb(b, p); if (f & 1) leb(b, p); }
          else if (kind === 3) { p.i += 2; }
        }
      } else if (id === 10) {
        const n = leb(b, p);
        for (let k = 0; k < n; k++) {
          const sz = leb(b, p);
          bodies.push({ idx: imports + k, size: sz + 1 });
          p.i += sz;
        }
      }
    }
    p.i = end;
  }
  const fns = bodies.map((f) => ({ name: names.get(f.idx) ?? `func[${f.idx}]`, size: f.size }));
  return { sections, fns, total: b.length };
}

// Crate of a Rust symbol: demangled `<crate::path as ..>` or `crate::path`, else the legacy `_ZN..` form.
export function crateOf(name) {
  let n = name;
  const m = /^(?:_ZN)?(?:\d+)?/.exec(n);
  if (n.startsWith("_ZN")) {
    const parts = [];
    let rest = n.slice(3);
    while (/^\d/.test(rest)) {
      const d = /^\d+/.exec(rest)[0];
      parts.push(rest.slice(d.length, d.length + +d));
      rest = rest.slice(d.length + +d);
    }
    n = parts.join("::");
  }
  void m;
  n = n.replace(/^<+/, "");
  return n.split("::")[0].replace(/ .*/, "") || "?";
}

export function groupOf(name, depth) {
  let n = name;
  if (n.startsWith("_ZN")) {
    const parts = [];
    let rest = n.slice(3);
    while (/^\d/.test(rest)) {
      const d = /^\d+/.exec(rest)[0];
      parts.push(rest.slice(d.length, d.length + +d));
      rest = rest.slice(d.length + +d);
    }
    parts.pop(); // the hash
    n = parts.join("::");
  }
  n = n.replace(/^<+/, "").replace(/<.*/, "");
  return n.split("::").slice(0, depth).join("::");
}

function main(argv) {
  const file = argv[2];
  const opt = (k, d) => (argv.includes(k) ? argv[argv.indexOf(k) + 1] : d);
  const top = +opt("--top", 40);
  const depth = +opt("--group", 1);
  const grep = opt("--grep", null);
  const a = parse(file);
  const agg = (r) => {
    const m = new Map();
    for (const f of r.fns) {
      const g = groupOf(f.name, depth);
      m.set(g, (m.get(g) ?? 0) + f.size);
    }
    return m;
  };
  const ma = agg(a);
  const other = opt("--diff", null);
  console.log(`total ${a.total}  code ${a.sections["#10"]}  data ${a.sections["#11"]}  names ${a.sections.name ?? 0}  fns ${a.fns.length}`);
  if (other) {
    const mb = agg(parse(other));
    const rows = [...new Set([...ma.keys(), ...mb.keys()])]
      .map((k) => [k, (ma.get(k) ?? 0) - (mb.get(k) ?? 0), ma.get(k) ?? 0])
      .sort((x, y) => Math.abs(y[1]) - Math.abs(x[1]));
    for (const [k, d, s] of rows.slice(0, top)) console.log(`${String(d).padStart(9)} ${String(s).padStart(9)}  ${k}`);
  } else if (grep) {
    const re = new RegExp(grep);
    for (const f of a.fns.filter((f) => re.test(f.name)).sort((x, y) => y.size - x.size).slice(0, top)) console.log(`${String(f.size).padStart(8)}  ${f.name}`);
  } else {
    const rows = [...ma.entries()].sort((x, y) => y[1] - x[1]).slice(0, top);
    for (const [k, s] of rows) console.log(`${String(s).padStart(9)}  ${k}`);
  }
}

// Functions whose size changed, by exact symbol (v0 names keep their crate hashes between builds of one tree).
export function fnDiff(a, b) {
  // The crate hashes and back-references change when a crate's source does; the names around them do not.
  const norm = (n) => n.replace(/C[sc][0-9A-Za-z]{8,14}_/g, "C_").replace(/B[0-9a-z]{1,3}_/g, "B_");
  const m = (r) => {
    const x = new Map();
    for (const f of r.fns) x.set(norm(f.name), (x.get(norm(f.name)) ?? 0) + f.size);
    return x;
  };
  const ma = m(a), mb = m(b);
  return [...new Set([...ma.keys(), ...mb.keys()])]
    .map((k) => ({ name: k, delta: (ma.get(k) ?? 0) - (mb.get(k) ?? 0) }))
    .filter((r) => r.delta !== 0)
    .sort((x, y) => Math.abs(y.delta) - Math.abs(x.delta));
}

function mainFnDiff(argv) {
  const o = argv[argv.indexOf("--fndiff") + 1];
  const top = argv.includes("--top") ? +argv[argv.indexOf("--top") + 1] : 40;
  const rows = fnDiff(parse(argv[2]), parse(o));
  console.log(`net ${rows.reduce((s, r) => s + r.delta, 0)} code bytes over ${rows.length} functions`);
  for (const r of rows.slice(0, top)) console.log(`${String(r.delta).padStart(8)}  ${r.name}`);
}

if (process.argv[1] && import.meta.url === new URL(process.argv[1], "file:").href) {
  if (process.argv.includes("--fndiff")) mainFnDiff(process.argv);
  else main(process.argv);
}
