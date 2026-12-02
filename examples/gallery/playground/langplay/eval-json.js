// Reads the tree of the JSON grammar: counts what is in it, warns about repeated keys and prints it
// again with two-space indentation. Nodes by rule name: Json, Value, Object, Pair, Array, String,
// Number, Literal.
import { fail, guarded, kidOf, kidsOf, line, needKid } from "./evalkit.js";

const MAX_OUT = 150;
const ESC = { n: "\n", t: "\t", r: "\r", b: "\b", f: "\f", "/": "/", "\\": "\\", '"': '"' };
const decode = (raw) => raw.replace(/\\(u[0-9a-fA-F]{4}|.)/gs, (_, c) => (c[0] === "u" && c.length === 5 ? String.fromCharCode(parseInt(c.slice(1), 16)) : ESC[c] ?? c));

export function evaluateJson(root, text) {
  return guarded((lines) => {
    if (root.r !== "Json") fail(`the evaluator reads trees whose start rule is named Json; this grammar starts at '${root.r}'`);
    const stats = { objects: 0, arrays: 0, strings: 0, numbers: 0, literals: 0, depth: 0 };
    const dups = [];
    const out = [];
    const put = (s) => { if (out.length < MAX_OUT) out.push(s); else if (out.length === MAX_OUT) out.push("…"); };
    // Values are printed as they are visited, so nothing is built that a deep value could overflow twice.
    function value(vn, depth, ind, prefix, suffix) {
      stats.depth = Math.max(stats.depth, depth);
      const v = needKid(vn, "Object", "Array", "String", "Number", "Literal");
      const src = text.slice(v.s, v.e);
      switch (v.r) {
        case "Object": {
          stats.objects++;
          const pairs = kidsOf(v, "Pair");
          if (pairs.length === 0) { put(`${ind}${prefix}{}${suffix}`); break; }
          put(`${ind}${prefix}{`);
          const seen = new Set();
          pairs.forEach((p, i) => {
            const key = decode(text.slice(needKid(p, "String").s + 1, needKid(p, "String").e - 1));
            if (seen.has(key)) dups.push(key);
            seen.add(key);
            value(needKid(p, "Value"), depth + 1, ind + "  ", `${JSON.stringify(key)}: `, i < pairs.length - 1 ? "," : "");
          });
          put(`${ind}}${suffix}`);
          break;
        }
        case "Array": {
          stats.arrays++;
          const items = kidsOf(v, "Value");
          if (items.length === 0) { put(`${ind}${prefix}[]${suffix}`); break; }
          put(`${ind}${prefix}[`);
          items.forEach((it, i) => value(it, depth + 1, ind + "  ", "", i < items.length - 1 ? "," : ""));
          put(`${ind}]${suffix}`);
          break;
        }
        case "String": stats.strings++; put(`${ind}${prefix}${JSON.stringify(decode(src.slice(1, -1)))}${suffix}`); break;
        case "Number": stats.numbers++; put(`${ind}${prefix}${src}${suffix}`); break;
        default: stats.literals++; put(`${ind}${prefix}${src}${suffix}`);
      }
    }
    value(needKid(root, "Value"), 1, "", "", "");
    const top = needKid(needKid(root, "Value"), "Object", "Array", "String", "Number", "Literal").r.toLowerCase();
    lines.push(line("value", `a JSON ${top}, nested ${stats.depth} deep`));
    lines.push(line("text", `${stats.objects} objects, ${stats.arrays} arrays, ${stats.strings} strings, ${stats.numbers} numbers, ${stats.literals} true/false/null`));
    for (const k of [...new Set(dups)]) lines.push(line("warn", `warning: the key ${JSON.stringify(k)} is repeated in one object; parsers differ on which one wins`));
    lines.push(line("head", "printed again, two-space indentation"));
    for (const o of out) lines.push(line("code", o));
    return `a JSON ${top}`;
  });
}
