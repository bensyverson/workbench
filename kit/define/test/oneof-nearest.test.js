// Which form's refusal a oneOf says, where one form is plainly the one the author meant: a handle written as text, or a
// handle of the wrong kind, where one form takes a handle; and an object where another form is one of a few words.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, name, data, program, handle, oneOf, enumOf } from "../index.js";
import { tone } from "../fixtures/holders.js";

const grammar = () => defineGrammar(defineDialect({ name: "mix" }), {
  root: "mix",
  shapes: { place: { x: "number" } },
  constructs: { mix: { opens: [name()], slots: {
    part: { kind: "decl", args: [program("part")] },
    from: { kind: "decl", args: [data(oneOf(handle("out", { of: "part" }), { control: "string" }))] },
    at: { kind: "decl", args: [data(oneOf(enumOf(["fit"]), "place"))] },
  } } },
});

/** The one diagnostic of a call. @param {(b: any, t: any) => any} call */
function said(call) {
  const t = /** @type {any} */ (tone()("a")).voice("v", { ratio: 1 });
  const ds = call(/** @type {any} */ (grammar())("m").part(t), t).check().filter((/** @type {any} */ d) => d.code === "B004");
  assert.equal(ds.length, 1);
  return `${ds[0].message}\n${ds[0].tip}`;
}

test("text that reads as a handle, or a handle of another side, is judged by the form that takes a handle", () => {
  assert.match(said((b) => b.from("a.out.level")), /write the handle, not text: a\.out\.level/);
  assert.match(said((b, t) => b.from(t.in.gain)), /a\.in\.gain is an in handle, and this takes out/);
  assert.match(said((b) => b.from(5)), /fits none of its 2 forms/);
});

test("an object is judged by the form that takes one, and a word by the form that lists words", () => {
  assert.match(said((b) => b.at({ x: 1, y: 2 })), /has the key 'y'/);
  assert.match(said((b) => b.at("fill")), /expected one of "fit", got "fill"/);
});
