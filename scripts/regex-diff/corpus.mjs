// Writes bench/tests/regex/tests.bench: the hand corpus, a group per feature of the subset, with
// every expected answer taken from node's RegExp (flags plus `u`), indices in code points.
// crates/wb-cli/tests/it/regex_package.rs runs it on every engine.
//
// Usage: node scripts/regex-diff/corpus.mjs [--check]

import { readFileSync, writeFileSync } from "node:fs";
import { benchLiteral, v8All, v8Answer } from "./regex-diff.mjs";

/** A case is [pattern, flags, input]. @type {Record<string, [string, string, string][]>} */
const FIND = {
  Literals: [
    ["abc", "", "xxabcabc"],
    ["é", "", "café"],
    ["😀", "", "a😀b"],
    ["\\.\\*\\+\\?\\(\\)\\[\\]\\{\\}\\|\\^\\$\\\\\\/", "", ".*+?()[]{}|^$\\/"],
    ["a\\nb", "", "anb a\nb"],
    ["\\t\\r\\f\\v\\0", "", "\t\r\f\v\0"],
    ["", "", "abc"],
    ["z", "", "abc"],
  ],
  Dot: [
    ["a.c", "", "abc"],
    ["a.c", "", "a\nc a\u2028c a😀c"],
    ["a.c", "s", "a\nc"],
  ],
  Classes: [
    ["[a-c]+", "", "xxbcaz"],
    ["[^a-c]+", "", "abxyzc"],
    ["[^,]+", "", ",,ab,cd"],
    ["[\\d-]+", "", "tel 555-12"],
    ["[a\\-z]+", "", "-za-m"],
    ["[a-]+", "", "b-a-"],
    ["[\\b]", "", "ab\b"],
    ["[\\n\\t]+", "", "nt\n\t"],
    ["[]", "", "abc"],
    ["[^]+", "", "a\nb"],
    ["[\\W\\d]+", "", "ab1 2!cd"],
    ["[^\\s\\d]+", "", "  12ab3"],
    ["[😀-😂]", "", "x😁"],
    ["[.*+?({|]+", "", "a.*+?({|b"],
  ],
  Escapes: [
    ["\\d+", "", "ab 123 c"],
    ["\\D+", "", "12ab34"],
    ["\\w+", "", "é_a1 b"],
    ["\\W+", "", "ab, cd"],
    ["\\s+", "", "a \u00a0\u2003\ufeff b"],
    ["\\S+", "", "  ab  "],
  ],
  Anchors: [
    ["^ab", "", "abab"],
    ["^b", "", "ab"],
    ["ab$", "", "abab"],
    ["a$", "", "a\n"],
    ["[^,]{0,3}$", "s", "a\nS 😀"],
    ["([^a-z]){1,2}$", "s", "a\u017f,𝕑"],
    ["\\bcat\\b", "", "concat cat."],
    ["\\Bcat", "", "cat concat"],
    ["\\b", "", "  a"],
    ["\\bé", "", "é aé"],
    ["^$", "", ""],
  ],
  Groups: [
    ["(a)(b)?c", "", "ac"],
    ["(?:ab)+", "", "ababx"],
    ["((a)b)c", "", "abc"],
    ["(\\w+)@(\\w+)", "", "mail ben@example now"],
    ["()", "", "a"],
  ],
  Alternation: [
    ["a|ab", "", "ab"],
    ["ab|a", "", "ab"],
    ["x|y|zz", "", "azzy"],
    ["a(b|)c", "", "ac"],
    ["(a|ab)(c|bcd)(d*)", "", "abcd"],
    ["foo|bar|baz|qux", "", "a qux"],
  ],
  Quantifiers: [
    ["a*", "", "aaab"],
    ["a*?b", "", "aaab"],
    ["a+?", "", "aaa"],
    ["a??b", "", "ab"],
    ["a{2}", "", "aaaaa"],
    ["a{2,}", "", "aaaaa"],
    ["a{2,}?", "", "aaaaa"],
    ["a{1,3}", "", "aaaaa"],
    ["a{1,3}?b", "", "aaaab"],
    ["a{0}b", "", "ab"],
    ["(a){0,2}?c", "", "aac"],
    ["<.+>", "", "<a><b>"],
    ["<.+?>", "", "<a><b>"],
    // The deepest nesting the package takes, which is also its deepest call chain.
    ["(?:b|".repeat(32) + "a" + ")*".repeat(32), "", "abac"],
    ["(a{2,3})*b", "", "aaaaaaab"],
  ],
  CapturesInRepeats: [
    ["(a)*", "", "aaa"],
    ["(a|b)*c", "", "abac"],
    ["(?:(a)|b)*", "", "ab"],
    ["(?:(a)|(b))+", "", "aba"],
    ["(z)((a+)?(b+)?(c))*", "", "zaacbbbcac"],
    ["(a*)b\\b", "", "aab"],
    ["(a){3}", "", "aaaa"],
    ["((a)|b){2}", "", "ab"],
    ["(\\d{2,3}){2}", "", "123456789"],
    ["(a+?)*?b", "", "aaab"],
    ["(.*?)(\\d+)", "", "abc123"],
    ["(.*)(\\d+)", "", "abc123"],
  ],
  EmptyLoops: [
    ["(a*)*", "", "b"],
    ["(a*)*b", "", "aaab"],
    ["(a*)+", "", "b"],
    ["(a*?)*", "", "aaa"],
    ["(a|)*b", "", "aab"],
    ["(|a)*", "", "aaa"],
    ["(|a)+?b", "", "aab"],
    ["(a?)??b", "", "ab"],
    ["(?:a*?)+?$", "", "aaa"],
    ["(\\b|a)*c", "", "aac"],
    ["((a?)*)*x", "", "aax"],
    ["(a?b??)*c", "", "abbac"],
    ["(?:(a*?)b?)*", "", "aabab"],
    ["(a|$)*", "", "aa"],
    ["(a*){2,4}", "", "aab"],
    ["(?:()|a){0,3}b", "", "aab"],
  ],
  FlagM: [
    ["^b", "m", "a\nb"],
    ["a$", "m", "a\nb"],
    ["^.+$", "m", "\r\nfoo\u2028bar"],
    ["^$", "m", "a\n\nb"],
  ],
  FlagS: [
    ["a.+b", "s", "a\n\r\u2029b"],
    ["(.)", "s", "\n"],
  ],
};

/** The caseless cases run alone, within the default budgets. @type {[string, string, string][]} */
const CASELESS = [
  ["abc", "i", "xABC"],
  ["é+", "i", "cafÉé"],
  ["k+", "i", "KKk"],
  ["s+", "i", "ſSs"],
  ["ß", "i", "SS ẞ"],
  ["σ+", "i", "ΣςσA"],
  ["[a-z]+", "i", "1AbCſK2"],
  ["[^a-z]+", "i", "AbCſK12,x"],
  ["[^,]+", "i", ",,Ab,cd"],
  ["[^k]", "i", "kKKx"],
  ["\\w+", "i", " ſK_"],
  ["\\W+", "i", "aſK, !b"],
  ["[\\w]+", "i", " ſK_"],
  ["[\\W]+", "i", "aſK, !b"],
  ["[^\\W]+", "i", " ſKb!"],
  ["[^\\w]+", "i", "aſK, !b"],
  ["\\D+", "i", "1aB2"],
  ["\\S+", "i", " aB "],
  ["[\\S]+[\\D]", "i", " aB1 c"],
  ["\\b.", "i", "-ſ"],
  ["a\\Bb", "i", "AB"],
  ["(a|B)*c", "i", "AbaC"],
  ["[À-Þ]+", "i", "xàéþ"],
  ["^b.C$", "ims", "a\nB\nc"],
];

/** [pattern, flags, what the failure message holds]. */
const REFUSED = [
  ["(a)\\1", "", "backreferences"],
  ["\\k<a>", "", "backreferences"],
  ["a(?=b)", "", "lookaround"],
  ["a(?!b)", "", "lookaround"],
  ["(?<=a)b", "", "lookaround"],
  ["(?<!a)b", "", "lookaround"],
  ["(?<n>a)", "", "named groups"],
  ["\\p{L}", "", "unicode properties"],
  ["[\\P{L}]", "", "unicode properties"],
  ["a", "g", "the 'g' flag"],
  ["a", "y", "the 'y' flag"],
  ["a", "ii", "the 'i' flag twice"],
  ["\\x41", "", "the \\x escape"],
  ["\\u0041", "", "the \\u escape"],
  ["\\cJ", "", "the \\c escape"],
  ["\\q", "", "the \\q escape"],
  ["\\-", "", "the \\- escape"],
  ["[\\B]", "", "the \\B escape"],
  ["\\01", "", "syntax error"],
  ["*a", "", "nothing to repeat"],
  ["a**", "", "nothing to repeat"],
  ["a|+", "", "nothing to repeat"],
  ["^*", "", "nothing to repeat"],
  ["\\b+", "", "nothing to repeat"],
  ["a{", "", "syntax error"],
  ["a{,2}", "", "syntax error"],
  ["{2}", "", "nothing to repeat"],
  ["a}", "", "syntax error"],
  ["]", "", "syntax error"],
  ["a)", "", "syntax error"],
  ["(a", "", "syntax error"],
  ["[a", "", "syntax error"],
  ["a\\", "", "syntax error"],
  ["(?i:a)", "", "syntax error"],
  ["a{2,1}", "", "syntax error"],
  ["[z-a]", "", "syntax error"],
  ["[\\d-z]", "", "syntax error"],
  ["[a-\\d]", "", "syntax error"],
  ["a{1001}", "", "a repeat count over 1000"],
  ["a{99999999999999999999}", "", "a repeat count over 1000"],
  ["(?:a{1000}){1000}", "", "too large"],
  ["(?:(?:(?:){1000}){1000}){1000}x{1000}y{1000}", "", "too large"],
  ["(".repeat(40) + "a" + ")".repeat(40), "", "nested"],
];

/** [pattern, flags, input] for findAll and replace. @type {[string, string, string][]} */
const ALL = [
  ["a", "", "banana"],
  ["a*", "", "baaac"],
  ["x*", "", "abc"],
  ["x*", "", ""],
  ["", "", "😀a"],
  ["a*?", "", "aa"],
  ["\\b", "", "ab cd"],
  ["^|,", "", "a,b"],
  ["$", "m", "a\nb"],
  ["(a)|b", "", "abab"],
  ["a*b|a", "", "aaaa"],
  ["[^,]+", "i", "a,B,,c"],
];

const list = (/** @type {string[]} */ items) => "[" + items.map(benchLiteral).join(", ") + "]";

const spans = (/** @type {{ start: number, end: number, caps: (number[] | null)[] }} */ m) =>
  m.caps.map((c) => (c === null ? "-" : c[0] + ":" + c[1])).join(" ");

/** @param {[string, string, string]} c */
function findWant([pattern, flags, input]) {
  const a = v8Answer({ pattern, flags, input });
  if (a.kind === "none") return "N";
  if (a.kind !== "match") throw new Error("no V8 answer for " + pattern + ": " + a.kind);
  return spans(a);
}

/** @param {[string, string, string]} c */
function allWant([pattern, flags, input]) {
  const { spans: found, replaced } = v8All({ pattern, flags, input });
  return found.map((m) => m[0] + ":" + m[1]).join(" ") + "|" + replaced;
}

const rows = (/** @type {string[][]} */ cases) => cases.map((c) => "    " + list(c)).join(",\n");

export function corpus() {
  const groups = Object.entries(FIND).map(
    ([name, cases]) => `fn check${name}() -> [String] {
  return finds([
${rows(cases.map((c) => [...c, findWant(c)]))}
  ])
}
`,
  );
  const names = [...Object.keys(FIND), "Refused", "All"];
  return `bench 1
// generated by scripts/regex-diff/corpus.mjs from V8: do not edit.
// The \`regex\` package's hand corpus, a group per feature (crates/wb-cli/tests/it/regex_package.rs
// wants every check empty on every engine). A find case is [pattern, flags, input, answer]: the
// code-point span of the match and of each capture, "-" for an unset one, N for no match.

use regex { compile, find, findAll, matches, replace }

fn spans(text: String, pattern: String, flags: String) -> String {
  match compile(pattern, flags) {
    .ok(prog) => {
      let found = find(text, prog)
      if found == none {
        if matches(text, prog) { return "matches disagrees with find" }
        return "N"
      }
      if !matches(text, prog) { return "matches disagrees with find" }
      var parts: [String] = []
      for c in found.captures {
        if c == none {
          parts.push("-")
        } else {
          parts.push("{c.start}:{c.end}")
        }
      }
      return parts.join(" ")
    }
    .failed(_) => { return "F" }
  }
}

fn finds(cases: [[String]]) -> [String] {
  var bad: [String] = []
  for c in cases {
    let got = spans(c[2], c[0], c[1])
    if got != c[3] { bad.push("/{c[0]}/{c[1]} on \\"{c[2]}\\": got {got}, wanted {c[3]}") }
  }
  return bad
}

${groups.join("\n")}
fn checkRefused() -> [String] {
  var bad: [String] = []
  let cases: [[String]] = [
${rows(REFUSED)}
  ]
  for c in cases {
    match compile(c[0], c[1]) {
      .ok(_) => { bad.push("/{c[0]}/{c[1]} compiled") }
      .failed(msg) => {
        if !msg.contains(c[2]) { bad.push("/{c[0]}/{c[1]}: {msg}, wanted {c[2]}") }
      }
    }
  }
  return bad
}

fn checkAll() -> [String] {
  var bad: [String] = []
  let cases: [[String]] = [
${rows(ALL.map((c) => [...c, allWant(c)]))}
  ]
  for c in cases {
    match compile(c[0], c[1]) {
      .ok(prog) => {
        var parts: [String] = []
        for m in findAll(c[2], prog) { parts.push("{m.start}:{m.end}") }
        let got = parts.join(" ") + "|" + replace(c[2], prog, "-")
        if got != c[3] { bad.push("/{c[0]}/{c[1]} on \\"{c[2]}\\": got {got}, wanted {c[3]}") }
      }
      .failed(msg) => { bad.push("/{c[0]}/{c[1]}: {msg}") }
    }
  }
  return bad
}

fn check() -> [String] {
  return ${names.map((n) => "check" + n + "()").join(" +\n    ")}
}

// Run within the default step and cell budgets: a caseless class costs no scan of the code points.
fn checkCaseless() -> [String] {
  return finds([
${rows(CASELESS.map((c) => [...c, findWant(c)]))}
  ])
}

// The adversarial pattern for a backtracking engine, on 10,000 characters, within the default budgets.
fn adversarial() -> [String] {
  var text = ""
  for _ in 0 ..< 1000 { text += "aaaaaaaaaa" }
  return [spans(text, "(a*)*b", ""), spans(text + "b", "(a*)*b", "")]
}
`;
}

export const CORPUS = new URL("../../bench/tests/regex/tests.bench", import.meta.url);

if (process.argv[1]?.endsWith("corpus.mjs")) {
  if (process.argv.includes("--check")) {
    process.exit(readFileSync(CORPUS, "utf8") === corpus() ? 0 : 1);
  }
  writeFileSync(CORPUS, corpus());
}
