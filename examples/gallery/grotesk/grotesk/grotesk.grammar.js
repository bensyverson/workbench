import { defineGrammar, data, name, enumOf, listOf } from "kit/define";
import { grotesk } from "./grotesk.dialect.js";
import { PARAM_NAMES, PARAM_LIMITS } from "./face.js";
import { HEIGHTS } from "./custom.js";

const whole = data("number", { min: 32, max: 1114111, whole: true });
const x = data("number", { min: -400, max: 1400 });
const height = enumOf(HEIGHTS);

export const face = defineGrammar(grotesk, {
  root: "face",
  params: { slot: "param" },
  constructs: {
    face: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        kern: { kind: "decl", args: [data(listOf({ pair: "string", value: data("number", { min: -300, max: 300 }) }))], once: true, required: true },
      },
      check(record, ctx) {
        for (const n of PARAM_NAMES) {
          const p = record.params?.[n];
          if (p === undefined) {
            ctx.error("T102", `the face declares no param '${n}'`, { tip: `write .param("${n}", { value, min, max }); a face declares ${PARAM_NAMES.join(", ")}` });
            continue;
          }
          const [lo, hi] = PARAM_LIMITS[n];
          if (p.min === undefined || p.max === undefined) ctx.error("T103", `param '${n}' needs both min and max`, { tip: `write .param("${n}", { value: ${p.value}, min: ${lo}, max: ${hi} })` });
          else if (p.min < lo || p.max > hi) ctx.error("T103", `param '${n}' may range ${lo} to ${hi} at most, not ${p.min} to ${p.max}`, { tip: `write min: ${lo} and max: ${hi}, or a narrower range inside them` });
        }
        if (record.params === undefined || PARAM_NAMES.some((n) => record.params[n] === undefined)) return;
        const v = (n) => record.params[n].value;
        if (v("xHeight") >= v("capHeight")) ctx.error("T100", `x-height ${v("xHeight")} is not below cap height ${v("capHeight")}`, { tip: "lower xHeight or raise capHeight; capitals stand taller than lowercase" });
        if (v("descender") >= 0) ctx.error("T101", `the descender ${v("descender")} is not below the baseline`, { tip: "write a negative descender, such as -200" });
        if (v("ascender") < v("xHeight")) ctx.error("T100", `the ascender ${v("ascender")} is below the x-height ${v("xHeight")}`, { tip: "raise ascender above xHeight" });
        if (v("ascender") < v("capHeight")) ctx.warn("T107", `the ascender ${v("ascender")} is below the cap height ${v("capHeight")}`, { tip: "an ascender usually stands at or above the cap height" });
        if (v("stem") * 2.4 > 440 * v("width")) ctx.warn("T108", `a stem of ${v("stem")} at width ${v("width")} closes the counters of n, o and u`, { tip: "lower the stem weight or raise the width" });
        const seen = new Set();
        record.kern.forEach((k, i) => {
          if (Array.from(k.pair).length !== 2) ctx.error("T104", `kerning pair ${i + 1} (${JSON.stringify(k.pair)}) is not two characters`, { tip: 'write pair: "AV", the left character then the right' });
          else if (seen.has(k.pair)) ctx.warn("T105", `kerning pair ${JSON.stringify(k.pair)} is set twice`, { tip: "the last one wins; delete the other" });
          seen.add(k.pair);
        });
        for (const g of record.glyph) {
          if (!g.calls.some((c) => c.slot === "metrics")) ctx.error("T106", `glyph '${g.glyph}' has no metrics`, { tip: `write .metrics({ code: 43 }), the code point it draws` });
        }
      },
    },
    glyph: {
      parent: "face",
      opens: [name("glyph")],
      record: "calls",
      slots: {
        metrics: { kind: "decl", args: [data({ code: whole })], once: true },
        stem: { kind: "decl", args: [data({ x, from: height, to: height })] },
        bar: { kind: "decl", args: [data({ x0: x, x1: x, at: height })] },
        ring: { kind: "decl", args: [data({ x0: x, x1: x, from: height, to: height })] },
        arch: { kind: "decl", args: [data({ x0: x, x1: x })] },
      },
    },
  },
});
