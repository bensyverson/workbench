// A test fixture for frames and wires with no picture in them: `boxes`, a root Dialect for one box of its own pixels
// (`size`), carrying a marked point (`mark`, a value output) and taking a point (`focus`, a value input) and a ping (an
// Event input whose record has a point). Two boxes with different Dialect names are two frames a glue places on each
// other: the box of a panel anchored along the top of a page, a point on a wire converted between them. Not a founding
// example. It lives beside test/, since every file under a test/ folder runs as a test.

import { defineDialect, defineGrammar, exact, vector, name, data } from "../index.js";

/** The boxes Dialect's declaration. @returns {Record<string, any>} */
export function boxesDecl() {
  return {
    name: "boxes",
    numberType: "f64",
    types: { pt: vector(2, "f64") },
    spaces: { none: { pure: true } },
    objects: { In: { label: "the inputs (inp)", members: {} } },
    globals: { inp: "In" },
    inputs: { object: "In", name: "inp" },
    targets: { js: { accepts: "*", compare: exact() } },
    slots: { unused: { params: [], returns: "f64", space: "none" } },
    state: { t: "f64", at: "pt" },
    frames: { px: { dims: 2, note: "pixels; x right, y down; (0, 0) is the top-left corner", extent: (/** @type {any} */ r) => ({ min: [0, 0], max: [r.size.width, r.size.height] }) } },
    ports: {
      in: {
        focus: { seam: "point2@px", default: [0, 0], note: "the point the box looks at" },
        ping: { seam: "Event<{ at: point2@px }>", note: "a point to note" },
      },
      out: {
        mark: { seam: "point2@px", note: "the box's marked point", from: (/** @type {any} */ s) => s.at },
      },
    },
    text: () => "",
  };
}

/** The boxes Grammar over a Dialect `change` may edit first. @param {(d: Record<string, any>) => void} [change] */
export function boxes(change = () => {}) {
  const d = boxesDecl();
  change(d);
  return defineGrammar(defineDialect(/** @type {any} */ (d)), {
    root: "boxes",
    constructs: { boxes: { opens: [name()], slots: { size: { kind: "decl", args: [data({ width: data("number"), height: data("number") })], once: true, required: true } } } },
  });
}
