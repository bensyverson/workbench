// The panel's update in place: by identity, so a scroll position and a drag stay with their box.
import { test } from "node:test";
import assert from "node:assert/strict";
import { patchPanel, metaOf } from "../panel-patch.js";
import { fakeDocument } from "../fixtures/fake-dom.js";

const doc = fakeDocument();
const box = () => doc.createElementNS("http://www.w3.org/1999/xhtml", "div");
/** @param {string} key @param {Record<string, any>} [more] @returns {any} */
const item = (key, more = {}) => ({ key, tag: "div", css: "left:0px", attrs: {}, children: [], ...more });
const keys = (/** @type {any} */ parent) => parent.childNodes.map((/** @type {any} */ c) => c.getAttribute("data-k"));
const keyed = (/** @type {string} */ k, /** @type {Record<string, any>} */ more = {}) => item(k, { attrs: { "data-k": k }, ...more });
const range = (/** @type {string} */ value) => item("s", { tag: "input", attrs: { type: "range", min: "0", max: "10", step: "any" }, value });

test("elements are made once and kept while their identity lasts", () => {
  const parent = box();
  patchPanel(parent, [keyed("a"), keyed("b")], { doc });
  const [a, b] = parent.childNodes;
  const made = doc.created;
  patchPanel(parent, [keyed("a", { css: "left:4px" }), keyed("b")], { doc });
  assert.equal(doc.created, made);
  assert.deepEqual(parent.childNodes, [a, b]);
  assert.equal(a.getAttribute("style"), "left:4px");
});

test("one added or removed at the front leaves the others their own elements", () => {
  const parent = box();
  patchPanel(parent, [keyed("a"), keyed("b")], { doc });
  const [a, b] = parent.childNodes;
  patchPanel(parent, [keyed("new"), keyed("a"), keyed("b")], { doc });
  assert.deepEqual(keys(parent), ["new", "a", "b"]);
  assert.equal(parent.childNodes[1], a);
  patchPanel(parent, [keyed("b")], { doc });
  assert.deepEqual(parent.childNodes, [b]);
  assert.equal(a.parentNode, null);
});

test("a changed order moves the elements; while a control is held, none is moved", () => {
  const parent = box();
  patchPanel(parent, [keyed("a"), keyed("b")], { doc });
  const [a, b] = parent.childNodes;
  patchPanel(parent, [keyed("b"), keyed("a")], { doc, held: () => false, still: true });
  assert.deepEqual(parent.childNodes, [a, b]);
  patchPanel(parent, [keyed("b"), keyed("a")], { doc });
  assert.deepEqual(parent.childNodes, [b, a]);
});

test("text, attributes and what a box sends follow the new drawing", () => {
  const parent = box();
  const press = { kind: "send" };
  patchPanel(parent, [item("t", { tag: "button", attrs: { disabled: "" }, meta: { off: true }, children: [item("l", { tag: "span", text: "one" })] })], { doc });
  const [el] = parent.childNodes;
  assert.deepEqual(metaOf(el), { off: true });
  patchPanel(parent, [item("t", { tag: "button", meta: { press }, children: [item("l", { tag: "span", text: "two" })] })], { doc });
  assert.equal(el.getAttribute("disabled"), null);
  assert.equal(el.childNodes[0].textContent, "two");
  assert.deepEqual(metaOf(el), { press });
  patchPanel(parent, [item("t", { tag: "button", children: [] })], { doc });
  assert.equal(metaOf(el), undefined);
});

// a text node replaced under a press gets no click from Safari
test("a changed label is written into the text node that is there", () => {
  const parent = box();
  const button = (/** @type {string} */ text) => item("b", { tag: "button", children: [item("l", { tag: "span", text })] });
  patchPanel(parent, [button("3 left")], { doc });
  const span = parent.childNodes[0].childNodes[0];
  const [node] = span.childNodes;
  const made = doc.created;
  patchPanel(parent, [button("2 left")], { doc });
  assert.equal(span.childNodes[0], node);
  assert.equal(node.nodeValue, "2 left");
  assert.equal(doc.created, made);
  patchPanel(parent, [button("")], { doc });
  patchPanel(parent, [button("none")], { doc });
  assert.deepEqual([span.childNodes.length, span.textContent], [1, "none"]);
});

test("a range input follows the drawing's value, except the one a person holds", () => {
  const parent = box();
  patchPanel(parent, [range("2")], { doc });
  const [input] = parent.childNodes;
  assert.equal(input.value, "2");
  input.value = "7";
  patchPanel(parent, [range("3")], { doc, held: (/** @type {any} */ el) => el === input });
  assert.equal(input.value, "7");
  patchPanel(parent, [range("3")], { doc });
  assert.equal(input.value, "3");
});
