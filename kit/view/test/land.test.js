// The frame rule as the shell applies it (kit/API.md: a frame fixes where a point lands and nothing else). The author
// writes one <svg> whose geometry is in frame units and marks labels and handles with their frame point; `land` gives
// the tree the page holds: the geometry scaled to the box, each marked element at its point in CSS pixels.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseMarkup, printMarkup } from "../markup.js";
import { land } from "../land.js";

const extent = { min: [0, -50], max: [200, 50] };
/** @param {string} text @param {any} [e] */
const landed = (text, e = extent) => { const r = parseMarkup(text); assert.ok(r.ok); return land(r.nodes, e); };

test("the geometry goes in a nested svg with the extent as its viewBox; a marked element goes beside it, at its point in percent", () => {
  const r = landed(`<svg class="mine"><path d="M0 0L200 0"/><circle wb-grip="g" wb-at="50 0" r="6"/><text wb-at="200 50" dx="4">end</text></svg>`);
  assert.deepEqual(r.problems, []);
  assert.equal(printMarkup(r.nodes),
    `<svg class="mine" width="100%" height="100%">`
    + `<svg wb-layer="frame" viewBox="0 -50 200 100" preserveAspectRatio="none" width="100%" height="100%" overflow="visible"><path d="M0 0L200 0"/></svg>`
    + `<svg wb-layer="at" x="25%" y="50%" overflow="visible"><g class="wb-upright"><circle wb-grip="g" wb-at="50 0" r="6"/></g></svg>`
    + `<svg wb-layer="at" x="100%" y="100%" overflow="visible"><g class="wb-upright"><text wb-at="200 50" dx="4">end</text></g></svg>`
    + `</svg>`);
});

test("a marked element inside a group is lifted out of the scaled geometry, in document order", () => {
  const r = landed(`<svg><g class="k"><line x1="0" y1="0" x2="1" y2="1"/><text wb-at="100 0">mid</text></g><text wb-at="0 -50">top</text></svg>`);
  assert.deepEqual(r.problems, []);
  const text = printMarkup(r.nodes);
  assert.match(text, /<g class="k"><line[^>]*\/><\/g><\/svg><svg wb-layer="at" x="50%" y="50%"/);
  assert.match(text, /mid<\/text><\/g><\/svg><svg wb-layer="at" x="0%" y="0%"/);
});

test("the same shape lands as the same shape: a moved point changes two attributes and nothing else", () => {
  const a = printMarkup(landed(`<svg><circle wb-at="50 0" r="6"/></svg>`).nodes);
  const b = printMarkup(landed(`<svg><circle wb-at="60 0" r="6"/></svg>`).nodes);
  assert.equal(a.replace(`x="25%"`, `x="30%"`).replace(`wb-at="50 0"`, `wb-at="60 0"`), b);
});

test("what cannot land is a problem that says what to write", () => {
  const messages = (/** @type {string} */ text, /** @type {any} */ e = extent) => landed(text, e).problems.map((p) => p.message).join("\n");
  assert.match(messages(`<div>hello</div>`), /one <svg> root/);
  assert.match(messages(`<svg/><svg/>`), /one <svg> root/);
  assert.match(messages(`<svg viewBox="0 0 1 1"/>`), /viewBox.*leave it out/);
  assert.match(messages(`<svg><text x="3" y="4">label</text></svg>`), /<text>.*wb-at/);
  // a wb-at that is not two numbers is gestures.js's to report; here the element is left out and nothing throws
  assert.equal(printMarkup(landed(`<svg><circle wb-at="oops" r="1"/></svg>`).nodes).includes("circle"), false);
});

test("with no frame nothing lands: the markup is the page's as written, and a frame point there is a problem", () => {
  const r = landed(`<div><span wb-at="1 2">x</span></div>`, null);
  assert.equal(printMarkup(r.nodes), `<div><span wb-at="1 2">x</span></div>`);
  assert.match(r.problems.map((p) => p.message).join("\n"), /wb-at.*no frame/);
  assert.deepEqual(landed(`<div>plain</div>`, null).problems, []);
});

/** The wb- attributes of each element around the first `tag`, outermost first, the shell's own left out. */
const holding = (/** @type {any[]} */ nodes, /** @type {string} */ tag, /** @type {object[]} */ above = []) => {
  for (const n of nodes) {
    if (typeof n === "string") continue;
    if (n.tag === tag) return above;
    const gesture = Object.keys(n.attrs).some((k) => k.startsWith("wb-") && k !== "wb-layer");
    const found = /** @type {any} */ (holding(n.children, tag, gesture ? [...above, n.attrs] : above));
    if (found) return found;
  }
  return null;
};

test("a marked element inside a handle stays inside it once lifted: every gesture element around it still holds it", () => {
  const r = landed(`<svg><g class="k" wb-over='{"lane":1}'><g wb-drag="move" wb-value='{"card":1}' wb-from="3 4" wb-point="to"><rect/><g><text wb-at="100 0">name</text></g></g></g><g wb-grip="g" wb-index="2"><circle wb-at="0 0" r="4"/></g></svg>`);
  assert.deepEqual(r.problems, []);
  const lifted = /** @type {any} */ (r.nodes[0]).children.slice(1);
  assert.deepEqual(holding([lifted[0]], "text"), [{ "wb-over": '{"lane":1}' }, { "wb-drag": "move", "wb-value": '{"card":1}', "wb-from": "3 4", "wb-point": "to" }]);
  assert.deepEqual(holding([lifted[1]], "circle"), [{ "wb-grip": "g", "wb-index": "2" }]);
});

test("what holds a lifted element carries its gesture attributes alone, and an element with none around it lands as before", () => {
  const plain = printMarkup(landed(`<svg><g class="k" id="a"><text wb-at="100 0">name</text></g></svg>`).nodes);
  assert.match(plain, /<g class="wb-upright"><text wb-at="100 0">name<\/text><\/g>/);
  const held = printMarkup(landed(`<svg><g class="k" id="a" wb-drag="m"><text wb-at="100 0">name</text></g></svg>`).nodes);
  assert.match(held, /<g class="wb-upright"><g wb-drag="m"><text wb-at="100 0">name<\/text><\/g><\/g>/);
});
