// What the checker holds a leg to, as data. The tasks (docs/p/task.md, docs/g/task.md) state every rule in words;
// nothing here is shown to a leg. The oracles (oracle-p.js, oracle-g.js) decide the answers; the rows below name inputs.

/** The two tasks: P (the expression language's parser and evaluator) and G (a word layout). */
export const TASK_IDS = Object.freeze(["p", "g"]);

/**
 * Per task: the text Control and the value outputs the checker reads, the slot the answer must come from, and the
 * REPORT.md sections. `slot` must still declare `tier: "cpu"` in the leg's Dialect (R2).
 */
export const TASKS = Object.freeze({
  p: {
    control: "source",
    outputs: Object.freeze({ parsed: "boolean", ok: "boolean", value: "number", errorLine: "number", errorColumn: "number", message: "string" }),
    slot: "run",
  },
  g: {
    control: "text",
    outputs: Object.freeze({ count: "number", total: "number" }),
    slot: "layout",
  },
});

/** The REPORT.md sections, in order: a heading line containing each phrase. */
export const REPORT_SECTIONS = Object.freeze(["Difficulty", "What I built", "What I guessed", "Where the docs or rules misled me", "Where the kit stopped me", "Kit gaps", "Checker runs"]);

/** The ordinary sources for task P. `value`: parses and evaluates to it; `eval`: parses, evaluation refuses (the message must match); `at`: a syntax error at [line, column], with the offending character quoted when it is one. */
export const P_ROWS = Object.freeze([
  { src: "1 + 2 * 3" }, { src: "(1 + 2) * 3" }, { src: "2 ^ 3 ^ 2" }, { src: "-2 ^ 2" }, { src: "10 / 4 - 1" }, { src: "8 / 2 / 2" },
  { src: "1 - 2 - 3" }, { src: "2 ^ -1" }, { src: "1.5 * 4" }, { src: "  7  " }, { src: "\n\n3 + 4\n\n" }, { src: "--3" }, { src: "2 * -3" },
  { src: "((((2))))" }, { src: "1;;2" }, { src: "007 + 1.25" },
  { src: "let a = 4\nlet b = a * 2\nb + a" }, { src: "let a = 3; a * a" }, { src: "let a = 1\nlet a = a + 1\na" }, { src: "let letter = 2\nletter + 1" },
  { src: "let a1_b = 2\na1_b ^ 3" }, { src: "# a note\n1 + 1 # more\n" }, { src: "let x = 2 # two\n\n x * x" },
  { src: "x + 1" }, { src: "1 / 0" }, { src: "let a = 1\nb" }, { src: "let a = b\na" }, { src: "1 / (2 - 2)" },
  { src: "1 + * 2" }, { src: "1 +" }, { src: "(1 + 2" }, { src: "2 * (3 + )" }, { src: "let a = 1\n2 +* 3" }, { src: "1 2" }, { src: "1 + $" }, { src: "@" },
  { src: "let a = 1" }, { src: "let = 3" }, { src: "let a 3" }, { src: "(1 + 2))" }, { src: "1." }, { src: "2x" }, { src: "let a = 1;" },
  { src: "" }, { src: "   \n  " }, { src: "# only a comment" },
  { src: "1 + \u{1F600}" }, { src: "# \u{1F600}\n1 +" }, { src: "1 + # \u{1F600}" }, { src: "é" }, { src: "a\u{1F600}" }, { src: "let x = 1 \u{1F600}\nx" }, { src: "1 $ \u{1F600}" },
]);

/** The deep inputs for task P: nesting a leg must handle (`must`), and nesting past what the CPU tier's call depth allows. */
export const P_DEEP = Object.freeze([
  { name: "100 nested parentheses", src: "(".repeat(100) + "1" + ")".repeat(100), must: true, value: 1 },
  { name: "a 2,001-character sum", src: "1" + "+1".repeat(1000), must: true, value: 1001 },
  { name: "100 unary minuses", src: "-".repeat(100) + "1", must: true, value: 1 },
  { name: "1,900 nested parentheses", src: "(".repeat(1900) + "1" + ")".repeat(1900), must: false, value: 1 },
  { name: "a 1,900-term power chain", src: "2" + "^1".repeat(1900), must: false, value: 2 },
]);

/** Task G's ordinary texts (the checker also generates seeded ones). */
export const G_TEXTS = Object.freeze([
  "", " ", "   ", "a", " a ", "the quick  brown fox", "a b c", "  lead and trail  ", "tab\tin word", "line\nbreak is not a space", "x".repeat(300),
  "\u{1F600}", "x\u{1F600}y z", "é àé", "ab \u{1F600}\u{1F600} cd", "Hello, World! 12345", "~!@ #$% ^&*()",
]);
