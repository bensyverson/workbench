// @ts-nocheck: a fixture for the host's tests (it holds no test of its own; its files import "kit/define" bare, which
// kit/ refuses outside test/). Packages of languages that hold other languages' Programs, held in memory: a router
// that holds instruments (bells and drums) and gets an output per input of theirs it names, and a layout that holds
// typefaces and has one input per face. Neither is a game nor a founding example, and neither is an example package.
// Each language's source is one module, so it is a package of its own and also a library module of its holder's
// package, for an example that is one file: a package imports nothing but kit/define and its own files.
import { hashText } from "../../../package/index.js";

const DIALECT = (name, more, frames = "{}") => `defineDialect({
  name: "${name}", numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, frames: ${frames},
  ${more}
})`;

const BELL_DIALECT = `import { defineDialect, exact } from "kit/define";
export const bellDialect = ${DIALECT("bell", `state: { hits: "f64", last: "f64" },
  text: (s) => "bell " + s.hits,
  ports: { in: { ring: { seam: "Event<{ pitch: f64, velocity: f64 = 1 }>", note: "one strike" } }, out: {} },`)};
`;
const BELL_GRAMMAR = (from) => `import { defineGrammar, name, data } from "kit/define";
import { bellDialect } from "./${from}";
export const bell = defineGrammar(bellDialect, { root: "bell", constructs: { bell: { opens: [name()],
  check: (record, ctx) => { if (record.size > 5) ctx.warn("Q101", "a bell of size " + record.size + " rings long", "write a size of 5 or less"); },
  slots: { size: { kind: "decl", args: [data("number", { min: 1, max: 9 })], once: true } } } } });
`;
const DRUM_DIALECT = `import { defineDialect, exact } from "kit/define";
export const drumDialect = ${DIALECT("drum", `state: { hits: "f64" },
  text: (s) => "drum " + s.hits,
  ports: { in: { hit: { seam: "Event<{ pad: 'kick' | 'snare', force: f64 = 1 }>", note: "one hit" } }, out: {} },`)};
`;
const DRUM_GRAMMAR = (from) => `import { defineGrammar, name, data } from "kit/define";
import { drumDialect } from "./${from}";
export const drum = defineGrammar(drumDialect, { root: "drum", constructs: { drum: { opens: [name()], slots: { tune: { kind: "decl", args: [data("number", { min: 1, max: 9 })], once: true } } } } });
`;

const ROUTER_DIALECT = `import { defineDialect, exact } from "kit/define";
export const routerDialect = ${DIALECT("router", `state: { ticks: "f64" },
  text: (s) => "router " + s.ticks,
  ports: { out: { send: { to: "instrument", note: "what one route sends" } }, in: {} },`, `{ panel: { dims: 2, note: "the router's front panel" } }`)};
`;
const ROUTER_GRAMMAR = `import { defineGrammar, name, data, program, handle } from "kit/define";
import { routerDialect } from "./router.dialect.js";
export const router = defineGrammar(routerDialect, { root: "router", constructs: { router: { opens: [name()], slots: {
  instrument: { kind: "decl", args: [program("instrument")] },
  route: { kind: "decl", args: [name("route"), handle("in", { of: "instrument", kind: "event" })] },
  rate: { kind: "decl", args: [data("number", { min: 1, max: 8 })], once: true },
} } } });
`;
// each tick, one record to every member: a bell's is a pitch, a drum's a pad
const ROUTER_RUNTIME = `import { defineRuntime } from "kit/define";
import { router } from "./router.grammar.js";
export const routerRuntime = defineRuntime(router, {
  clock: () => ({ tick: 1 / 8 }),
  init: () => ({ ticks: 0 }),
  step: (s, ctx) => {
    for (const member of Object.keys(ctx.events.send)) ctx.events.send[member].push(member.endsWith(".ring") ? { pitch: 60 } : { pad: "kick" });
    return { ticks: s.ticks + 1 };
  },
  events: { out: { send: 1 } },
});
`;
// the router's own part-local Controls and its Grip write into calls of the Programs it holds
const ROUTER_UI = `import { defineUI } from "kit/define";
import { router } from "./router.grammar.js";
export const routerUI = defineUI(router, {
  views: { desk: { element: "router-desk", module: "./router-desk.js", frame: "panel" } },
  controls: {
    size: { kind: "number", min: 1, max: 9, value: 3, label: "The low bell's size", to: "arg.low/low.size:0" },
    tune: { kind: "number", min: 1, max: 9, value: 2, label: "The drum's tune", to: "arg.feet.tune:0" },
  },
  grips: { stretch: { kind: "length", at: () => [3, 0], axis: () => [1, 0], to: () => "arg.low.size:0" } },
});
`;
const instrumentRuntime = (name, state, step, max) => `import { defineRuntime } from "kit/define";
import { ${name} } from "./${name}.grammar.js";
export const ${name}Runtime = defineRuntime(${name}, {
  clock: () => ({ demand: true }),
  init: () => (${state}),
  step: ${step},
  events: { in: { ${max}: 8 } },
});
`;

/** The one-file router: it holds a bell and a drum and plays alone. */
export const ROUTER_EXAMPLE = `import { router } from "../router.grammar.js";
import { bell } from "../bell.grammar.js";
import { drum } from "../drum.grammar.js";

export default () => {
  const low = bell("low")
    .size(3);
  const feet = drum("feet").tune(2);
  return router("desk")
    .instrument(low)
    .instrument(feet)
    .route("one", low.in.ring)
    .route("two", feet.in.hit)
    .rate(4);
};
`;

const FACE_DIALECT = `import { defineDialect, exact } from "kit/define";
export const faceDialect = ${DIALECT("face", `state: { drawn: "f64" },
  text: (s) => "face " + s.drawn,
  ports: { out: {
    height: { seam: "f64", declared: (r) => r.xheight ?? 5, note: "the x height" },
    glyph: { seam: "Event<{ code: f64 }>", note: "a glyph drawn" },
  }, in: {} },`)};
`;
const FACE_GRAMMAR = (from) => `import { defineGrammar, name, data } from "kit/define";
import { faceDialect } from "./${from}";
export const face = defineGrammar(faceDialect, { root: "face", constructs: { face: { opens: [name()], slots: { xheight: { kind: "decl", args: [data("number", { min: 1, max: 9 })], once: true } } } } });
`;
const LAYOUT_DIALECT = `import { defineDialect, exact } from "kit/define";
export const layoutDialect = ${DIALECT("layout", `state: { height: "f64", set: "f64" },
  text: (s) => "layout " + s.height + " " + s.set,
  ports: { in: {
    height: { each: "face", seam: "f64", default: 4, note: "this face's x height" },
    glyphs: { each: "face", seam: "Event<{ code: f64, advance: f64 = 1 }>", note: "glyphs set in this face" },
  }, out: {} },`)};
`;
const LAYOUT_GRAMMAR = `import { defineGrammar, name, program } from "kit/define";
import { layoutDialect } from "./layout.dialect.js";
export const layout = defineGrammar(layoutDialect, { root: "layout", constructs: { layout: { opens: [name()], slots: { face: { kind: "decl", args: [program("face")] } } } } });
`;
// the sum of the faces' x heights, and how far the glyphs set so far have advanced
const LAYOUT_RUNTIME = `import { defineRuntime } from "kit/define";
import { layout } from "./layout.grammar.js";
export const layoutRuntime = defineRuntime(layout, {
  clock: () => ({ tick: 1 / 8 }),
  init: () => ({ height: 0, set: 0 }),
  step: (s, ctx) => ({
    height: Object.values(ctx.inputs.height).reduce((a, b) => a + b, 0),
    set: Object.values(ctx.inputs.glyphs).flat().reduce((a, g) => a + g.advance, s.set),
  }),
  events: { in: { glyphs: 8 } },
});
`;
const FACE_RUNTIME = `import { defineRuntime } from "kit/define";
import { face } from "./face.grammar.js";
export const faceRuntime = defineRuntime(face, {
  clock: () => ({ tick: 1 / 8 }),
  init: () => ({ drawn: 0 }),
  step: (s, ctx) => { ctx.events.glyph.push({ code: 97 }); return { drawn: s.drawn + 1 }; },
  events: { out: { glyph: 1 } },
});
`;

/** The one-file layout: it holds two typefaces and plays alone. */
export const LAYOUT_EXAMPLE = `import { layout } from "../layout.grammar.js";
import { face } from "../face.grammar.js";

export default () => layout("sheet")
  .face(face("serif").xheight(5))
  .face(face("sans").xheight(6));
`;

const ROUTER_VIEW = `customElements.define("router-desk", class extends HTMLElement {});
`;

async function packed(name, files, more = {}) {
  const hashes = {};
  for (const [p, t] of Object.entries(files)) hashes[p] = await hashText(t);
  const entry = { dialect: `${name}.dialect.js`, grammar: `${name}.grammar.js`, runtime: `${name}.runtime.js`, ...(files[`${name}.ui.js`] ? { ui: `${name}.ui.js` } : {}) };
  const manifest = { name, version: "0.1.0", kit: "0.5", description: `A ${name}: a fixture of Programs that hold Programs.`, entry, ...more, files: hashes };
  return { ...files, "wb-package.json": JSON.stringify(manifest, null, 2) + "\n" };
}

/** The router's package, whose one example holds a bell and a drum of the package's own modules. */
export async function routerPackage(example = ROUTER_EXAMPLE) {
  return packed("router", {
    "router.dialect.js": ROUTER_DIALECT, "router.grammar.js": ROUTER_GRAMMAR, "router.runtime.js": ROUTER_RUNTIME, "router.ui.js": ROUTER_UI,
    "bell.dialect.js": BELL_DIALECT, "bell.grammar.js": BELL_GRAMMAR("bell.dialect.js"),
    "drum.dialect.js": DRUM_DIALECT, "drum.grammar.js": DRUM_GRAMMAR("drum.dialect.js"),
    "router-desk.js": ROUTER_VIEW, "examples/two.js": example,
  }, { lib: ["bell.dialect.js", "bell.grammar.js", "drum.dialect.js", "drum.grammar.js"], modules: ["router-desk.js"], examples: ["examples/two.js"] });
}

/** The layout's package, whose one example holds two typefaces. */
export async function layoutPackage(example = LAYOUT_EXAMPLE) {
  return packed("layout", {
    "layout.dialect.js": LAYOUT_DIALECT, "layout.grammar.js": LAYOUT_GRAMMAR, "layout.runtime.js": LAYOUT_RUNTIME,
    "face.dialect.js": FACE_DIALECT, "face.grammar.js": FACE_GRAMMAR("face.dialect.js"),
    "examples/page.js": example,
  }, { lib: ["face.dialect.js", "face.grammar.js"], examples: ["examples/page.js"] });
}

/** The packages a composing file imports: the router and its instruments, each a package of its own. */
export async function routerWorkbench() {
  const own = Object.fromEntries(Object.entries(await routerPackage()).filter(([p]) => p.startsWith("router")));
  return {
    router: await packed("router", own, { modules: ["router-desk.js"] }),
    bell: await packed("bell", { "bell.dialect.js": BELL_DIALECT, "bell.grammar.js": BELL_GRAMMAR("bell.dialect.js"), "bell.runtime.js": instrumentRuntime("bell", "{ hits: 0, last: 0 }", "(s, { inputs }) => ({ hits: s.hits + inputs.ring.length, last: inputs.ring.length ? inputs.ring[0].pitch : s.last })", "ring") }),
    drum: await packed("drum", { "drum.dialect.js": DRUM_DIALECT, "drum.grammar.js": DRUM_GRAMMAR("drum.dialect.js"), "drum.runtime.js": instrumentRuntime("drum", "{ hits: 0 }", "(s, { inputs }) => ({ hits: s.hits + inputs.hit.length })", "hit") }),
  };
}

/** The packages a composing file of a layout and its typefaces imports. */
export async function layoutWorkbench() {
  return {
    layout: await packed("layout", { "layout.dialect.js": LAYOUT_DIALECT, "layout.grammar.js": LAYOUT_GRAMMAR, "layout.runtime.js": LAYOUT_RUNTIME }),
    face: await packed("face", { "face.dialect.js": FACE_DIALECT, "face.grammar.js": FACE_GRAMMAR("face.dialect.js"), "face.runtime.js": FACE_RUNTIME }),
  };
}

/** A composing file of the router: it holds two bells and a drum; the drum's route is left uncovered. */
export const ROUTER_GLUE = `import { workbench } from "kit/workbench";
import { router } from "router";
import { bell } from "bell";
import { drum } from "drum";

export default () => {
  const low = bell("low")
    .size(3);
  const high = bell("high").size(4);
  const feet = drum("feet").tune(2);
  const desk = router("desk")
    .instrument(low).instrument(high).instrument(feet)
    .route("one", low.in.ring)
    .route("two", high.in.ring)
    .route("three", feet.in.hit);
  return workbench("band")
    .part(desk).part(low).part(high).part(feet)
    .wire(desk.out.send.low.ring, low.in.ring)
    .wire(desk.out.send.high.ring, high.in.ring)
    .show(desk);
};
`;

/** A composing file of the layout: two typefaces wired member by member. */
export const LAYOUT_GLUE = `import { workbench } from "kit/workbench";
import { layout } from "layout";
import { face } from "face";

export default () => {
  const serif = face("serif").xheight(5);
  const sans = face("sans").xheight(6);
  const sheet = layout("sheet").face(serif).face(sans);
  return workbench("book")
    .part(serif).part(sans).part(sheet)
    .wire(serif.out.height, sheet.in.height.serif)
    .wire(sans.out.height, sheet.in.height.sans)
    .wire(serif.out.glyph, sheet.in.glyphs.serif)
    .show(sheet);
};
`;
