import { esc, frame, heading, MONO, DIM } from "./look.js";

const NOTATION = [
  ["Name = expr", "a rule (Name <- expr also works); the first rule is where parsing starts"],
  ['"text" or \'text\'', "that exact text; \\n \\t \\\\ and a quote can be escaped"],
  ["[a-z0-9_]  [^\"]", "one character from the set; ^ turns it round"],
  [".", "any one character"],
  ["a b", "a, then b"],
  ["a / b", "a; if that fails, b instead (ordered: the first that matches wins)"],
  ["a*  a+  a?", "zero or more, one or more, zero or one"],
  ["!a  &a", "check that a does not (or does) come next, without using any text"],
  ["( ... )", "group"],
  ["# comment", "to the end of the line; an indented line continues the rule above"],
];

const row = ([code, text]) => `<tr><td style="${MONO};padding:1px 12px 1px 0;white-space:nowrap;vertical-align:top">${esc(code)}</td><td style="padding:1px 0">${esc(text)}</td></tr>`;

export function render(snapshot) {
  const s = snapshot.state;
  return frame(
    heading("Help: the grammar notation")
    + `<div style="flex:1;overflow:auto">`
    + `<table style="border-collapse:collapse">${NOTATION.map(row).join("")}</table>`
    + `<p><b>Silent rules.</b> A rule whose name starts with <code>_</code> matches text but leaves no node in the tree, so blanks and punctuation helpers do not clutter it. If one fails, an error names it without its underscore.</p>`
    + `<p><b>Errors.</b> The place marked is the farthest one any rule reached. What could have come next is the set of things tried and failed there; a failed <code>!.</code> says "end of input".</p>`
    + `<p><b>Limits.</b> A parse stops after ${esc(s.budget.toLocaleString("en-US"))} steps. The source is at most 2,048 characters and the grammar 4,096. The Lisp stops at 200 nested calls or 200,000 steps, and Brainfuck at 200,000 steps. The evaluators read the tree by rule name, so a grammar that renames <code>Sum</code> or <code>Program</code> still parses and says it cannot be evaluated.</p>`
    + `<p style="${DIM}">Click an example to restore it after experimenting. Click a tree node to see the source it covers.</p>`
    + `</div>`,
  );
}
