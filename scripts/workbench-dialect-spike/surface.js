// SPIKE (leaf wPQDbH, 2026-11-29): the module a one-file workbench Program imports as "workbench". Not kept code.
//
//   import { workbench, page } from "workbench";
//   import { <package> } from "<package>";
//
//   export default ($) => {
//     const <part> = <package>("<part>")…;          // each part's Program, built with its own package's builder
//     return workbench("<name>")
//       .clock("<display | audio | none>")
//       .part(<part>)
//       .edge(<part>.frame.<frame>, <part>.frame.<frame>, "fit" | { scale, offset?, anchor? })
//       .wire(<part>.out.<port> | page.out.<control>, <part>.in.<port> | <part>.param.<param>, { rename?, set?, delay?, overflow? })
//       .stack("<node>", [<part>.view.<view>, …])
//       .tabs("<node>", [<item>, …])
//       .split("<node>", "<row | column>", [<fraction>, …], [<item>, …])
//       .show(<item>);
//   };
//
// An <item> is a view handle, a node's name, or a generated view's name.
//
// This wrapper is the measured cost of "Programs as argument values": the Definition API takes neither a Program nor
// a handle as an argument (B004), so each is turned into the data workbench.grammar.js declares, and the part's
// builder is kept beside the workbench Program for elaborate.js. The generated builder still does every check.
import { isHandle } from "../../kit/define/index.js";
import { page } from "../../kit/compose/index.js";
import { base, PAGE } from "./workbench.grammar.js";
import { unseen, hide } from "./stack.js";

export { page };
hide(import.meta.url);

/** Each workbench Program the wrapper made: its generated builder, and its parts' builders by name. @type {WeakMap<object, { builder: any, parts: Map<string, any> }>} */
const MADE = new WeakMap();
/** @param {unknown} v */
export const madeBy = (v) => (v !== null && typeof v === "object" ? MADE.get(v) : undefined);

/** @param {unknown} v */
const describe = (v) => (typeof v === "string" ? `the text ${JSON.stringify(v)}` : v === null || v === undefined ? String(v) : Array.isArray(v) ? "a list" : typeof v === "object" ? "an object" : `the ${typeof v} ${String(v)}`);
/** A handle as the Grammar's data. @param {any} v */
const handle = (v) => (!isHandle(v) ? { not: describe(v) } : v.part !== PAGE ? { part: v.part, side: v.side, name: v.name } : v.side === "out" ? { control: v.name } : { not: `page.${v.side}.${v.name}` });
/** @param {unknown} v */
const item = (v) => (typeof v === "string" ? v : handle(v));
/** @param {unknown} v */
const items = (v) => (Array.isArray(v) ? v.map(item) : v);
/** Which arguments of which slot hold handles. @type {Record<string, Array<((v: unknown) => unknown) | undefined>>} */
const HANDLES = { edge: [handle, handle], wire: [handle, handle], stack: [, items], tabs: [, items], split: [, , , items], show: [item] };

const NOT_A_PART = "a part is a Program built with its package's builder: const <part> = <package>(\"<part>\")…; then .part(<part>)";

/** Opens a workbench Program. @param {...unknown} opening */
export function workbench(...opening) {
  /** @type {Map<string, any>} */
  const parts = new Map();
  /** @type {any} */
  const builder = unseen(() => /** @type {any} */ (base)(...opening));
  /** @type {any} */
  const self = new Proxy(builder, {
    get(t, key) {
      // every builder answers .frame with its own frame handles (D031), so the glue's verb is a TypeError unless said here
      if (key === "frame") return () => { throw Object.assign(new Error("a workbench relates two frames with .edge: .edge(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, offset: [<x>, <y>] })"), { code: "G107" }); };
      const method = unseen(() => Reflect.get(t, key));   // an unknown method is the builder's own B001, at the author's line
      if (typeof method !== "function" || typeof key !== "string" || key === "check" || key === "build") return method;
      return (/** @type {unknown[]} */ ...args) => {
        let given = args.map((v, i) => HANDLES[key]?.[i]?.(v) ?? v);
        if (key === "part") {
          const h = /** @type {any} */ (args[0])?.out?.["?"];   // any handle of a builder names its Program and its Dialect
          if (!isHandle(h)) throw Object.assign(new Error(`.part(…) was handed ${describe(args[0])}; ${NOT_A_PART}`), { code: "G108" });
          if (h.dialect === "workbench") throw Object.assign(new Error(`.part(${h.part}): a workbench is not a part of another (nesting is parked)`), { code: "G108" });
          if (!parts.has(h.part)) parts.set(h.part, args[0]);
          given = [h.part, h.dialect];
        }
        const out = unseen(() => method.apply(t, given));
        return out === t ? self : out;
      };
    },
  });
  MADE.set(self, { builder, parts });
  return self;
}
