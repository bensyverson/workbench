// Test-only languages whose ports follow their Program: a rack that declares one port per channel, a pedal board whose
// inputs are a family and that publishes what it declares, and a sender that gets one output per input it names. No
// test lives here. Each call makes fresh definitions, so a test can pass its own checks.

import { defineDialect, defineGrammar, exact, name, ref, data, opt, oneOf, listOf, program, handle } from "../index.js";

/** The least a Dialect declares. @param {string} id @param {Record<string, any>} [more] */
export const dialectOf = (id, more = {}) => defineDialect({
  name: id, numberType: "f64", spaces: { plain: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
  slots: {}, state: { t: "f64", level: "f64" }, text: () => "", ...more,
});

/** The rack's ports: an Event output, an Event input and a value input, each one per channel. */
export const RACK_PORTS = () => ({
  out: { peak: { each: "channel", seam: "Event<{ db: f64 }>", note: "a peak on this channel" } },
  in: {
    cue: { each: "channel", seam: "Event<{ gain: f64 = 1 }>", delivery: { keepLast: 4 }, note: "play this channel" },
    level: { each: "channel", seam: "f64", default: 1, note: "this channel's level" },
    master: { seam: "f64", default: 1, note: "every channel's level" },
  },
});

/** A rack: `.channel("<name>")` declares one port of each family. @param {{ check?: any, ports?: any, state?: any }} [more] */
export const rack = (more = {}) => defineGrammar(dialectOf("rack", {
  objects: { In: { label: "the inputs (inp)", members: {} } }, globals: { inp: "In" }, inputs: { object: "In", name: "inp" },
  ports: more.ports ?? RACK_PORTS(), ...(more.state ? { state: more.state } : {}),
}), {
  root: "rack",
  constructs: { rack: { opens: [name()], ...(more.check ? { check: more.check } : {}), slots: {
    channel: { kind: "decl", args: [name("channel")] },
  } } },
});

/**
 * A pedal board: its Event inputs are one per pedal, and it publishes the pedals it declares as values known when
 * the Program is built. `declared` replaces what it publishes.
 * @param {{ names?: any, count?: any }} [declared] @param {Record<string, any>} [more]  Dialect keys to replace
 */
export const board = (declared = {}, more = {}) => defineGrammar(dialectOf("board", {
  ports: {
    in: {
      stomp: { each: "pedal", seam: "Event<{ force: f64 = 1, hold: bool = false }>", note: "step on this pedal" },
      reset: { seam: "Event<{ hard: bool = false }>", note: "release every pedal" },
    },
    out: {
      names: { seam: "list<str, 3>", declared: declared.names ?? ((/** @type {any} */ r) => Object.keys(r.pedal)), note: "the pedals, as declared" },
      size: { seam: "{ count: f64, first: str }", declared: declared.count ?? ((/** @type {any} */ r) => ({ count: Object.keys(r.pedal).length, first: Object.keys(r.pedal)[0] ?? "" })), note: "how many pedals" },
    },
  },
  ...more,
}), {
  root: "board",
  constructs: { board: { opens: [name()], slots: {
    pedal: { kind: "decl", args: [name("pedal"), data({ travel: "number" })] },
  } } },
});

/**
 * An instrument with no frames: an Event input, a value input and an Event output.
 * @param {Record<string, any>} [more]  Dialect keys to replace, such as a test's `state`
 */
export const bell = (more = {}) => defineGrammar(dialectOf("bell", {
  objects: { In: { label: "the inputs (inp)", members: {} } }, globals: { inp: "In" }, inputs: { object: "In", name: "inp" },
  ports: {
    in: {
      ring: { seam: "Event<{ pitch: f64, velocity: f64 = 1 }>", note: "one strike" },
      damp: { seam: "f64", default: 0, note: "how damped" },
    },
    out: { rang: { seam: "Event<{ pitch: f64 }>", note: "a strike that sounded" } },
  },
  ...more,
}), { root: "bell", constructs: { bell: { opens: [name()], slots: { size: { kind: "decl", args: [data("number")], once: true } } } } });

/** An instrument whose Event input is tagged with a frame of its own, one tagged only with the kit's s. */
export const theremin = () => defineGrammar(dialectOf("theremin", {
  frames: { hz: { dims: 1, note: "frequency in hertz" } },
  ports: { in: {
    glide: { seam: "Event<{ to: point1@hz = 440 }>", note: "move to a pitch" },
    hush: { seam: "Event<{ for: f64@s }>", note: "be silent for this long" },
  } },
}), { root: "theremin", constructs: { theremin: { opens: [name()], slots: {} } } });

/**
 * A sender: it holds instruments of any language and gets one Event output per input of theirs it names.
 * @param {{ check?: any, route?: any }} [checks]
 */
export const sender = (checks = {}) => defineGrammar(dialectOf("sender", {
  ports: {
    out: {
      send: { to: "instrument", note: "what one route sends" },
      count: { seam: "f64", from: "level", note: "routes sent" },
    },
  },
}), {
  root: "sender",
  constructs: { sender: { opens: [name()], ...(checks.check ? { check: checks.check } : {}), slots: {
    instrument: { kind: "decl", args: [program("instrument")] },
    route: { kind: "decl", args: [name("route"), handle("in", { of: "instrument", kind: "event" })], ...(checks.route ? { check: checks.route } : {}) },
    also: { kind: "decl", args: [data({ to: listOf(handle("in", { of: "instrument", kind: "event" })) })], once: true },
  } } },
});

/** A patch bay: it holds Programs and takes their members and their families. @param {{ check?: any, tap?: any }} [checks] */
export const bay = (checks = {}) => defineGrammar(dialectOf("bay"), {
  root: "bay",
  constructs: { bay: { opens: [name()], ...(checks.check ? { check: checks.check } : {}), slots: {
    unit: { kind: "decl", args: [program("unit")] },
    tap: { kind: "decl", args: [handle(["out", "in"], { of: "unit" })], ...(checks.tap ? { check: checks.tap } : {}) },
    meter: { kind: "decl", args: [handle("out", { of: "unit", kind: "event" })] },
    knob: { kind: "decl", args: [handle("in", { of: "unit", kind: "value" })] },
    all: { kind: "decl", args: [handle(["out", "in"], { of: "unit", family: true })] },
    allEvents: { kind: "decl", args: [handle("in", { of: "unit", family: true, kind: "event" })] },
    pick: { kind: "decl", args: [data(oneOf(handle("out", { of: "unit" }), handle("out", { of: "unit", family: true })))] },
    solo: { kind: "decl", args: [ref("unit"), opt(data("string"))] },
  } } },
});

/**
 * A typeface: it publishes its x height as a value known when built, and pushes the glyphs it draws.
 * @param {Record<string, any>} [more]  Dialect keys to replace
 */
export const typeface = (more = {}) => defineGrammar(dialectOf("typeface", {
  ports: { out: {
    height: { seam: "f64", declared: (/** @type {any} */ r) => r.xheight ?? 5, note: "the x height" },
    glyph: { seam: "Event<{ code: f64 }>", note: "a glyph drawn" },
  } },
  ...more,
}), { root: "typeface", constructs: { typeface: { opens: [name()], slots: { xheight: { kind: "decl", args: [data("number")], once: true } } } } });

/**
 * A page layout: it holds typefaces and has one value input and one Event input for each.
 * @param {Record<string, any>} [more]  Dialect keys to replace
 */
export const layout = (more = {}) => defineGrammar(dialectOf("layout", {
  ports: { in: {
    height: { each: "face", seam: "f64", required: true, note: "this face's x height" },
    glyphs: { each: "face", seam: "Event<{ code: f64, advance: f64 = 1 }>", note: "glyphs set in this face" },
  } },
  ...more,
}), { root: "layout", constructs: { layout: { opens: [name()], slots: { face: { kind: "decl", args: [program("face")] } } } } });
