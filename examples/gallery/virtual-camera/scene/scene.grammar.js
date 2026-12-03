import { defineGrammar, data, name, enumOf } from "kit/define";
import { sceneDialect } from "./scene.dialect.js";

export const scene = defineGrammar(sceneDialect, {
  root: "scene",
  constructs: {
    scene: {
      opens: [name()],
      slots: {
        room: {
          kind: "decl",
          args: [data({ eye: data("number", { min: 0.1, max: 2 }), backdrop: data("number", { min: 8, max: 40 }) })],
          once: true,
          required: true,
        },
        shape: {
          kind: "decl",
          args: [
            name("shape"),
            data({
              kind: enumOf(["ball", "card", "cone", "lamp"]),
              x: data("number", { min: -3, max: 3 }),
              y: data("number", { min: 0, max: 2 }),
              z: data("number", { min: 0.4, max: 7.8 }),
              size: data("number", { min: 0.02, max: 1 }),
              color: "string",
            }),
          ],
          check(call, ctx) {
            if (!/^#[0-9a-fA-F]{6}$/.test(call.args[1].color)) ctx.error("E001", `'${call.args[1].color}' is no color`, { tip: "write six hex digits after #", arg: 1 });
            if (Object.keys(ctx.program.shape ?? {}).length > 12) ctx.error("E002", "a scene takes at most 12 shapes", { tip: "remove a shape" });
          },
        },
      },
    },
  },
});
