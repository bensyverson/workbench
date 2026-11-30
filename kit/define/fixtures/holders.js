// Test-only languages that hold other languages' Programs (the stage 2 build plan, "serve more than the founding
// examples"): a routing language that holds instruments of two different languages and names their inputs with
// handles, and a layout language that holds typefaces and names them inside a tree of boxes. Each call makes fresh
// definitions, so a test can pass its own checks. No test lives here.

import { defineDialect, defineGrammar, exact, name, ref, data, opt, oneOf, listOf, recordOf, program, handle } from "../index.js";

/** The least a Dialect declares, with these ports. @param {string} id @param {Record<string, any>} [more] */
const dialectOf = (id, more = {}) => defineDialect({
  name: id, numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: {}, state: { t: "f64", level: "f64" }, text: () => "", ...more,
});

/** An instrument language: an Event input with a default field, a value input, an enum input, two outputs, a frame, params. */
export const tone = () => defineGrammar(dialectOf("tone", {
  objects: { In: { label: "the inputs (inp)", members: {} }, Params: { label: "the params ($)", members: {} } },
  globals: { inp: "In", $: "Params" },
  inputs: { object: "In", name: "inp" },
  params: { object: "Params", name: "$" },
  frames: { hz: { dims: 1, note: "frequency in hertz" } },
  ports: {
    in: {
      note: { seam: "Event<{ pitch: f64, velocity: f64 = 1, at: point1@hz = 440 }>", note: "one note to sound" },
      gain: { seam: "f64", default: 1, note: "the output level" },
      mode: { seam: "'soft' | 'hard'", default: "soft" },
    },
    out: {
      level: { seam: "f64", from: "level", note: "the level now" },
      done: { seam: "Event<{ pitch: f64 }>", note: "a note that ended" },
    },
  },
}), {
  root: "tone",
  params: { slot: "param" },
  constructs: { tone: { opens: [name()], slots: {
    voice: { kind: "decl", args: [name("voice"), data({ ratio: data("number", { above: 0 }) })] },
    param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
  } } },
});

/** A second instrument language, with an enum field and no value input. */
export const drum = () => defineGrammar(dialectOf("drum", {
  ports: {
    in: { hit: { seam: "Event<{ pad: 'kick' | 'snare', force: f64 = 1 }>", note: "one hit" } },
    out: { beat: { seam: "Event<{ pad: 'kick' | 'snare' }>", note: "a pad that sounded" } },
  },
}), {
  root: "drum",
  constructs: {
    drum: { opens: [name()], slots: { pad: { kind: "decl", args: [name("pad"), data({ tune: "number" })], required: true } } },
    fill: { parent: "drum", opens: [name("fill")], slots: { hits: { kind: "decl", args: [data("number", { min: 1 })], once: true } } },
  },
});

/**
 * A routing language: it holds instruments of any language (`.instrument`), or of the tone language only (`.lead`),
 * and names their members with handles.
 * @param {{ route?: any, tap?: any, check?: any }} [checks]  a slot's or the root's check
 * @param {typeof defineGrammar} [define]  how the Grammar is made: as a package's, or as the kit's own
 */
export const router = (checks = {}, define = defineGrammar) => define(dialectOf("router"), {
  root: "router",
  params: { slot: "param" },
  constructs: { router: { opens: [name()], ...(checks.check ? { check: checks.check } : {}), slots: {
    param: { kind: "decl", args: [name("param"), data({ value: "number" })], as: "params" },
    instrument: { kind: "decl", args: [program("instrument")] },
    lead: { kind: "decl", args: [program("instrument", { dialect: "tone" }), opt(data({ "octave?": "number" }))] },
    route: { kind: "decl", args: [name("route"), handle("in", { of: "instrument", kind: "event" }), opt(data(recordOf(oneOf("number", "string"))))], ...(checks.route ? { check: checks.route } : {}) },
    tap: { kind: "decl", args: [handle(["out", "param"], { of: "instrument" })], ...(checks.tap ? { check: checks.tap } : {}) },
    level: { kind: "decl", args: [handle("in", { of: "instrument", kind: "value" }), data("number")] },
    plan: { kind: "decl", args: [data({ steps: listOf({ to: handle("in", { of: "instrument" }), "at?": "number" }) })], once: true },
    solo: { kind: "decl", args: [ref("instrument")], once: true },
    tempo: { kind: "decl", args: [data("number")], once: true },
  } } },
});

/** A typeface language: a frame and a value output. */
export const face = () => defineGrammar(dialectOf("face", {
  frames: { em: { dims: 1, note: "one em of the face" } },
  ports: { out: { xHeight: { seam: "f64@em", from: "level", note: "the height of a lowercase x" } } },
}), {
  root: "face",
  constructs: { face: { opens: [name()], slots: { weight: { kind: "decl", args: [data("number", { min: 100, max: 900 })], once: true, required: true } } } },
});

/**
 * A layout language: it holds typefaces, and a box in its tree names one; it also shows Programs of any language and
 * places one of their views.
 * @param {{ view?: any, check?: any }} [checks]  the check of the slot that places a view, and the root's
 * @param {typeof defineGrammar} [define]  how the Grammar is made: as a package's, or as the kit's own
 */
export const layout = (checks = {}, define = defineGrammar) => define(dialectOf("layout"), {
  root: "layout",
  shapes: { box: { "text?": "string", "face?": ref("face"), "inside?": listOf("box") } },
  constructs: { layout: { opens: [name()], ...(checks.check ? { check: checks.check } : {}), slots: {
    face: { kind: "decl", args: [program("face", { dialect: "face" }), data({ size: "number" })] },
    page: { kind: "decl", args: [data("box")], once: true },
    margin: { kind: "decl", args: [data({ "top?": "number", "left?": "number" })], once: true },
    gutters: { kind: "decl", args: [data(recordOf("number"))], once: true },
    measure: { kind: "decl", args: [handle("frame", { of: "face" })], once: true },
    shows: { kind: "decl", args: [program("shown")] },
    place: { kind: "decl", args: [handle("view", { of: "shown" })], ...(checks.view ? { check: checks.view } : {}) },
  } } },
});
