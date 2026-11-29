// The shell's update in place, over a stand-in DOM with the few members the patch uses. The risk it answers: setting
// markup again on every snapshot would destroy focus, a caret, typed text and a handle mid-drag. So the old and new
// trees are walked together: attributes and text are patched, a subtree is replaced only where the tag differs, and
// the value of the input a person is in is never written.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseMarkup } from "../markup.js";
import { patch } from "../patch.js";
import { fakeDocument } from "../fixtures/fake-dom.js";

/** @param {string} text */
const tree = (text) => { const r = parseMarkup(text); assert.ok(r.ok, r.ok ? "" : r.message); return r.nodes; };
const setup = (/** @type {string} */ text) => {
  const doc = fakeDocument();
  const host = doc.createElementNS("http://www.w3.org/1999/xhtml", "wb-view");
  patch(host, tree(text), { doc });
  return { doc, host };
};

test("the first patch builds the tree, SVG elements in the SVG namespace and what a foreignObject holds back in HTML", () => {
  const { host } = setup(`<div><svg><circle r="2"/><foreignObject><p>x</p></foreignObject></svg><b>t</b></div>`);
  const ns = (/** @type {any} */ n) => n.namespaceURI.split("/").pop();
  const div = host.childNodes[0], svg = div.childNodes[0];
  assert.deepEqual([ns(div), ns(svg), ns(svg.childNodes[0]), ns(svg.childNodes[1]), ns(svg.childNodes[1].childNodes[0]), ns(div.childNodes[1])], ["xhtml", "svg", "svg", "svg", "xhtml", "xhtml"]);
  assert.equal(host.outer(), `<wb-view><div><svg><circle r="2"></circle><foreignObject><p>x</p></foreignObject></svg><b>t</b></div></wb-view>`);
});

test("the same shape is patched in place: every element is the one it was, with its attributes and text changed", () => {
  const { doc, host } = setup(`<svg><circle cx="1" class="a"/><text>one</text></svg>`);
  const svg = host.childNodes[0], circle = svg.childNodes[0], text = svg.childNodes[1], words = text.childNodes[0];
  doc.created = 0;
  patch(host, tree(`<svg><circle cx="2" r="5"/><text>two</text></svg>`), { doc });
  assert.equal(host.outer(), `<wb-view><svg><circle cx="2" r="5"></circle><text>two</text></svg></wb-view>`);
  assert.deepEqual([host.childNodes[0], svg.childNodes[0], svg.childNodes[1], text.childNodes[0]], [svg, circle, text, words]);
  assert.equal(doc.created, 0, "nothing was created");
});

test("a subtree is replaced only where the tag differs; a longer list gains nodes and a shorter one loses them from its end", () => {
  const { host } = setup(`<ul><li>a</li><li>b</li><li>c</li></ul>`);
  const ul = host.childNodes[0], [a, b] = ul.childNodes;
  patch(host, tree(`<ul><li>a</li><p>b</p></ul>`), { doc: host.ownerDocument });
  assert.equal(host.outer(), `<wb-view><ul><li>a</li><p>b</p></ul></wb-view>`);
  assert.equal(ul.childNodes[0], a);
  assert.notEqual(ul.childNodes[1], b);
  patch(host, tree(`<ul><li>a</li><p>b</p><li>d</li>tail</ul>`), { doc: host.ownerDocument });
  assert.equal(host.outer(), `<wb-view><ul><li>a</li><p>b</p><li>d</li>tail</ul></wb-view>`);
  // text where an element was, and an element where text was
  patch(host, tree(`<ul>lead<p>b</p><li>d</li><i/></ul>`), { doc: host.ownerDocument });
  assert.equal(host.outer(), `<wb-view><ul>lead<p>b</p><li>d</li><i></i></ul></wb-view>`);
});

test("a native control's value attribute is its value: the property follows it, since a typed-in input ignores its attribute", () => {
  const { host } = setup(`<form><input type="text" value="a"/><input type="checkbox"/><select value="x"><option>x</option><option>y</option></select><textarea value="t"/></form>`);
  const [text, box, select, area] = host.childNodes[0].childNodes;
  assert.deepEqual([text.value, box.checked, select.value, area.value], ["a", false, "x", "t"]);
  text.value = "typed";   // a person typed, then left the input
  patch(host, tree(`<form><input type="text" value="a"/><input type="checkbox" checked="checked"/><select value="y"><option>x</option><option>y</option></select><textarea value="u"/></form>`), { doc: host.ownerDocument });
  assert.deepEqual([text.value, box.checked, select.value, area.value], ["a", true, "y", "u"], "the snapshot's value is put back over what was typed");
  patch(host, tree(`<form><input type="text"/><input type="checkbox"/><select value="y"><option>x</option><option>y</option></select><textarea value="u"/></form>`), { doc: host.ownerDocument });
  assert.deepEqual([text.value, box.checked], ["", false]);
});

test("the input a person is in keeps its value and its checked state, while its other attributes are patched", () => {
  const { host } = setup(`<form><input type="range" min="0" max="1" value="0.2"/><input type="text" value="a"/><input type="checkbox"/></form>`);
  const [range, text, box] = host.childNodes[0].childNodes;
  range.value = "0.7"; text.value = "ab"; box.checked = true;
  const held = new Set([range, text, box]);
  patch(host, tree(`<form><input type="range" min="0" max="2" value="0.25"/><input type="text" value="a" class="warn"/><input type="checkbox"/></form>`), { doc: host.ownerDocument, keep: (el) => held.has(el) });
  assert.deepEqual([range.value, text.value, box.checked], ["0.7", "ab", true]);
  assert.equal(range.getAttribute("max"), "2");
  assert.equal(text.getAttribute("class"), "warn");
  assert.deepEqual(host.childNodes[0].childNodes, [range, text, box], "and it is the element it was");
  // once the person has left it, the same markup puts the snapshot's value back
  patch(host, tree(`<form><input type="range" min="0" max="2" value="0.25"/><input type="text" value="a" class="warn"/><input type="checkbox"/></form>`), { doc: host.ownerDocument });
  assert.deepEqual([range.value, text.value, box.checked], ["0.25", "a", false]);
});

test("a value that already holds is not written again, so a caret is not moved by a snapshot that agrees", () => {
  const { host } = setup(`<input type="text" value="a"/>`);
  const input = host.childNodes[0];
  input.writes = 0;
  patch(host, tree(`<input type="text" value="a"/>`), { doc: host.ownerDocument });
  assert.equal(input.writes, 0);
});

// Issue wBZMvp, finding 1: an SVG element keeps an attribute's case as it is set, so `WB-PARAM` on a <rect> would be
// an attribute the shell's selectors never find, while the same on a <button> sends. The patch writes one name.
test("a gesture attribute is written in lower case, on an SVG element as on an HTML one; every other name is as written", () => {
  const { host } = setup(`<svg viewBox="0 0 1 1"><rect WB-PARAM="p" Wb-Value="1"/></svg>`);
  assert.equal(host.outer(), `<wb-view><svg viewBox="0 0 1 1"><rect wb-param="p" wb-value="1"></rect></svg></wb-view>`);
  const rect = host.childNodes[0].childNodes[0];
  patch(host, tree(`<svg viewBox="0 0 1 1"><rect WB-PARAM="q" Wb-Value="1"/></svg>`), { doc: host.ownerDocument });
  assert.equal(host.childNodes[0].childNodes[0], rect);
  assert.deepEqual(rect.getAttributeNames(), ["wb-param", "wb-value"], "patched in place, under the one name");
  assert.equal(rect.getAttribute("wb-param"), "q");
});
