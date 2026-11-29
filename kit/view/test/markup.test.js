// The kit's own checker for a render view's markup: XML-style well-formed text into a small tree, or one problem with
// its line and column. The render check and the shell read markup through this one parser, so they agree on what a
// view's markup is.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseMarkup, printMarkup } from "../markup.js";

/** @param {string} text */
const nodes = (text) => { const r = parseMarkup(text); assert.ok(r.ok, r.ok ? "" : r.message); return r.nodes; };
/** @param {string} text */
const problem = (text) => { const r = parseMarkup(text); assert.ok(!r.ok, `parsed: ${text}`); return r; };

test("elements, attributes in order, text and self-closing tags become a tree", () => {
  assert.deepEqual(nodes(`<svg class="a" id='b'><circle r="3"/><text>hi <tspan>there</tspan></text></svg>`), [
    { tag: "svg", attrs: { class: "a", id: "b" }, children: [
      { tag: "circle", attrs: { r: "3" }, children: [] },
      { tag: "text", attrs: {}, children: ["hi ", { tag: "tspan", attrs: {}, children: ["there"] }] },
    ] },
  ]);
});

test("several roots are kept, and white space between roots is dropped", () => {
  assert.deepEqual(nodes(`  <p>a</p>\n  <p>b</p>\n`).map((n) => typeof n === "string" ? n : n.tag), ["p", "p"]);
  assert.deepEqual(nodes(""), []);
});

test("the five named entities and numeric references are decoded, in text and in attributes", () => {
  const [p] = nodes(`<p title="a &amp; b &quot;c&quot;">1 &lt; 2 &gt; 0 &apos;&#65;&#x42;&apos;</p>`);
  assert.equal(typeof p, "object");
  if (typeof p === "string") return;
  assert.equal(p.attrs.title, `a & b "c"`);
  assert.deepEqual(p.children, ["1 < 2 > 0 'AB'"]);
});

test("a comment is skipped", () => {
  assert.deepEqual(nodes(`<g><!-- a <b> note --><path d="M0 0"/></g>`), [{ tag: "g", attrs: {}, children: [{ tag: "path", attrs: { d: "M0 0" }, children: [] }] }]);
});

test("what is not well formed is one problem that says what to fix, with its line and column", () => {
  assert.match(problem(`<p>a`).message, /<p> is never closed.*<\/p>/);
  assert.match(problem(`<div><input type="range"></div>`).message, /<\/div> closes <input>.*<input …\/>/);
  assert.match(problem(`<p>a</p></p>`).message, /<\/p> closes nothing/);
  assert.match(problem(`<p class=a>x</p>`).message, /quote/);
  assert.match(problem(`<input disabled/>`).message, /disabled.*no value.*disabled="disabled"/);
  assert.match(problem(`<p a="1" a="2"/>`).message, /attribute a twice/);
  assert.match(problem(`<p>1 < 2</p>`).message, /&lt;/);
  assert.match(problem(`<p>a & b</p>`).message, /&amp;/);
  assert.match(problem(`<p>&nbsp;</p>`).message, /&nbsp;.*&#160;/);
  assert.match(problem(`<p title="a<b"/>`).message, /&lt;/);
  assert.match(problem(`<!DOCTYPE html><p/>`).message, /DOCTYPE/i);
  assert.match(problem(`<p><![CDATA[x]]></p>`).message, /CDATA/);
  assert.match(problem(`<p`).message, /ends inside/);
  assert.match(problem(`loose text`).message, /text outside any element/);
  const at = problem(`<g>\n  <p>\n</g>`);
  assert.deepEqual([at.line, at.column], [3, 1]);
});

test("printMarkup writes a tree back as text that parses to the same tree", () => {
  const text = `<div a="1 &amp; &quot;2&quot;"><input type="range"/>x &lt; y<b>z</b></div>`;
  assert.equal(printMarkup(nodes(text)), text);
});
