import { defineGrammar, name, data, ref } from "kit/define";
import { lensbenchDialect } from "./lensbench.dialect.js";

// A lens: its aperture (f-number) and field half-angle, the film's height, the surfaces in order
// (each a `surface` with its own name, so the page can point at its radius), and the aperture stop
// (a surface named by `stop`, which must be flat).
export const lensbench = defineGrammar(lensbenchDialect, {
  root: "lens",
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        aperture: { kind: "decl", args: [data("number", { min: 1, max: 16 })], once: true, required: true },
        fieldAngle: { kind: "decl", args: [data("number", { min: 0, max: 30 })], once: true, required: true },
        film: { kind: "decl", args: [data({ height: data("number", { min: 1, max: 100 }) })], once: true, required: true },
        stop: { kind: "decl", args: [ref("face")], once: true, required: true },
      },
      check(record, ctx) {
        // A child opened with name("face") records its name under `face`.
        const items = record.surface ?? [];
        if (items.length < 2) {
          ctx.error("Z001", "a lens needs at least two surfaces", { tip: "add a .surface(...) for each surface, object side first" });
          return;
        }
        items.forEach((s, i) => {
          const last = i === items.length - 1;
          if (!last && s.thickness == null) {
            ctx.error("Z002", `surface ${s.face} needs a thickness: the distance to the next surface`, { tip: `add .thickness(…) to ${s.face}` });
          }
          if (last && s.thickness != null) {
            ctx.error("Z003", `the last surface ${s.face} has no thickness: the image plane follows it at the back focal length`, { tip: `remove .thickness(…) from ${s.face}` });
          }
          if (s.radius != null && s.radius === 0) {
            ctx.error("Z004", `surface ${s.face} has radius 0`, { tip: "a flat surface has no .radius(…): leave it out" });
          }
        });
        const stop = items.find((s) => s.face === record.stop);
        if (stop && stop.radius != null) {
          ctx.error("Z005", `the aperture stop ${record.stop} is curved`, { tip: "the stop is a flat surface: leave its .radius(…) out" });
        }
      },
    },
    surface: {
      parent: "lens",
      opens: [name("face")],
      slots: {
        radius: { kind: "decl", args: [data("number", { min: -2000, max: 2000 })], once: true },
        thickness: { kind: "decl", args: [data("number", { min: 0, max: 500 })], once: true },
        glass: { kind: "decl", args: [data("string")], once: true, required: true },
        semi: { kind: "decl", args: [data("number", { min: 0.5, max: 200 })], once: true, required: true },
      },
    },
  },
});
