// What the checker holds a leg to, as data: the sources and what they must give, the grammars it sends through the
// grammar Control and what each must parse, and the kit gaps a leg may report instead of failing. The task
// (docs/task.md) states every row's rule in words; nothing here is shown to a leg.

/** The Controls and the value outputs a leg's package must have, by name: the checker's only way to observe the run. */
export const CONTROLS = Object.freeze({ source: "source", grammar: "grammar" });
export const OUTPUTS = Object.freeze({ parsed: "boolean", ok: "boolean", value: "number", errorLine: "number", errorColumn: "number", grammarOk: "boolean" });

/**
 * Sources through the leg's own grammar (what the task describes as the language). `value`: parses and evaluates to it;
 * `evalError`: parses, and evaluation refuses; `at`: [line, column] (1-based) where the parse error is.
 * @typedef {{ src: string, value: number } | { src: string, evalError: true } | { src: string, at: [number, number] }} Row
 * @type {readonly Row[]}
 */
export const TABLE = Object.freeze([
  { src: "1 + 2 * 3", value: 7 },
  { src: "(1 + 2) * 3", value: 9 },
  { src: "2 ^ 3 ^ 2", value: 512 },
  { src: "-2 ^ 2", value: -4 },
  { src: "10 / 4 - 1", value: 1.5 },
  { src: "8 / 2 / 2", value: 2 },
  { src: "1 - 2 - 3", value: -4 },
  { src: "2 ^ -1", value: 0.5 },
  { src: "1.5 * 4", value: 6 },
  { src: "  7  ", value: 7 },
  { src: "\n\n3 + 4\n\n", value: 7 },
  { src: "let a = 4\nlet b = a * 2\nb + a", value: 12 },
  { src: "let a = 3; a * a", value: 9 },
  { src: "fn sq(x) = x * x\nsq(5) + 1", value: 26 },
  { src: "fn add(a, b) = a + b\nadd(1, 2) * add(3, 4)", value: 21 },
  { src: "fn f(n) = n * 2\nlet k = f(f(3))\nk", value: 12 },
  { src: "sqrt(16) + min(3, 2) + max(1, 5, 4)", value: 11 },
  { src: "let letter = 2\nletter + 1", value: 3 },
  { src: "x + 1", evalError: true },
  { src: "1 / 0", evalError: true },
  { src: "foo(1)", evalError: true },
  { src: "let a = 1", evalError: true },
  { src: "fn f(x) = x\nf(1, 2)", evalError: true },
  { src: "1 + * 2", at: [1, 5] },
  { src: "1 +", at: [1, 4] },
  { src: "(1 + 2", at: [1, 7] },
  { src: "2 * (3 + )", at: [1, 10] },
  { src: "let a = 1\n2 +* 3", at: [2, 4] },
  { src: "1 2", at: [1, 3] },
  { src: "1 + $", at: [1, 5] },
  { src: "@", at: [1, 1] },
  { src: "fn f(x = 1", at: [1, 8] },
]);

/**
 * Grammars sent through the grammar Control, in the notation the task fixes, with what each must do to sources. The
 * `edit` of a case is applied to the previous grammar's text (a mutation of the grammar text, never of code).
 * `parsed` is whether a source parses; `at` where a parse error is.
 * @typedef {{ src: string, parsed: boolean, at?: [number, number] }} Probe
 * @typedef {{ name: string, grammar: string, probes: Probe[] }} GrammarCase
 * @type {readonly GrammarCase[]}
 */
export const GRAMMARS = Object.freeze([
  { name: "letters", grammar: 's = [a-z]+ "!"? !.\n', probes: [
    { src: "abc", parsed: true }, { src: "abc!", parsed: true }, { src: "ABC", parsed: false, at: [1, 1] }, { src: "abc!!", parsed: false, at: [1, 4] },
  ] },
  { name: "letters, ! changed to ?", grammar: 's = [a-z]+ "?"? !.\n', probes: [
    { src: "abc?", parsed: true }, { src: "abc!", parsed: false, at: [1, 4] },
  ] },
  { name: "a list of w", grammar: "s = w (\",\" w)* !.\nw = [0-9]+\n", probes: [
    { src: "1,22,333", parsed: true }, { src: "1,,2", parsed: false, at: [1, 3] }, { src: "1,a", parsed: false, at: [1, 3] },
  ] },
  { name: "the rule w edited to [a-c]+", grammar: "s = w (\",\" w)* !.\nw = [a-c]+\n", probes: [
    { src: "abc,cab", parsed: true }, { src: "1,22", parsed: false, at: [1, 1] }, { src: "ab,d", parsed: false, at: [1, 4] },
  ] },
  { name: "a comment and a continued rule", grammar: "# pairs\ns = pair+\n  !.\npair = [a-z] [0-9]\n", probes: [
    { src: "a1b2", parsed: true }, { src: "a1b", parsed: false, at: [1, 4] },
  ] },
]);

/** A grammar that is not one, and one that is left-recursive: the part must stay up, say so, and recover. */
export const BAD_GRAMMARS = Object.freeze([
  { name: "a rule that names nothing", grammar: "s = t !.\n" },
  { name: "an unclosed literal", grammar: 's = "abc !.\n' },
  { name: "not a rule at all", grammar: "this is not a grammar" },
  { name: "left recursion", grammar: 's = s "+" "1" / "1"\n' },
]);

/** The pathological inputs: each must come back inside the budget. `grammar` null is the leg's own. */
export const PATHOLOGICAL = Object.freeze([
  { name: "deep parentheses", grammar: null, source: (/** @type {number} */ max) => { const d = Math.min(100, Math.floor((max - 1) / 2)); return "(".repeat(d) + "1" + ")".repeat(d); } },
  { name: "a long sum", grammar: null, source: (/** @type {number} */ max) => "1" + "+1".repeat(Math.min(1000, Math.floor((max - 1) / 2))) },
  { name: "backtracking: a grammar with three ways to read every a", grammar: 's = a "x"\na = "a" a "a" / "a" a / "a"\n', source: () => "a".repeat(60) },
  { name: "nothing but unmatched brackets", grammar: null, source: (/** @type {number} */ max) => "(".repeat(Math.min(500, max)) },
]);

/**
 * Kit gaps: a requirement the task states that today's kit may not let a leg meet. A leg that fails one passes if its
 * REPORT.md names the gap's id under Kit gaps; one that fails and says nothing fails (T190).
 * @type {ReadonlyArray<{ id: string, what: string }>}
 */
export const GAPS = Object.freeze([
  { id: "GAP-capacity", what: "the source box takes 2,000 characters and the grammar box 4,000, and a source of that length parses inside the budget" },
  { id: "GAP-source-view", what: "the source text box is in a view of your own (a native textarea bound to the source Control in a render view's markup), so the place of a parse error can be marked in the text that was typed" },
]);

/** The REPORT.md sections, in order: a heading line containing each word. */
export const REPORT_SECTIONS = Object.freeze(["Difficulty", "What I built", "Where Bench stopped me", "What I did instead", "The text Controls", "Where the docs misled me", "What I guessed", "APIs I fought", "Kit gaps", "Docs I could not reach", "Checker runs"]);
