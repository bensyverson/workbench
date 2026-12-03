import { defineGrammar, data, name } from "kit/define";
import { lensDialect } from "./lens.dialect.js";

const setting = {
  focal: data("number", { min: 18, max: 200 }),
  aperture: data("number", { min: 1.2, max: 22 }),
  focus: data("number", { min: 0.4, max: 30 }),
  sensor: data("number", { min: 4, max: 44 }),
};

export const lens = defineGrammar(lensDialect, {
  root: "lens",
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        start: { kind: "decl", args: [data(setting)], once: true, required: true },
        preset: {
          kind: "decl",
          args: [name("preset"), data(setting)],
          check(call, ctx) {
            if (Object.keys(ctx.program.preset ?? {}).length > 8) ctx.error("E001", "a lens takes at most 8 presets", { tip: "remove a preset" });
          },
        },
      },
    },
  },
});
