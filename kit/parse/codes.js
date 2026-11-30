// The subset parser's codes, as README.md's table lists them: P… is a syntax error, S… what JavaScript allows and the
// subset does not. A tip on each diagnostic says what to write instead.

export const PARSE_CODES = Object.freeze({
  P001: "A lambda's unexpected token or character",
  P002: "An unterminated string, template or comment",
  P003: "A source that is not exactly one arrow function",
  P004: "Unsupported syntax: switch, class, function, try, throw, async/await, regex, labels, getters, object methods, for…in, rest elements",
  P005: "An invalid assignment or update target",
  S101: "A lambda's while or do…while: no checkable bound (Bench only; the CPU tier lifts it, and S112)",
  S102: "A lambda's new",
  S103: "A lambda's this",
  S104: "A lambda's template literal",
  S105: "A lambda's optional chaining ?.",
  S106: "A lambda's typeof, void or delete",
  S107: "A lambda's in or instanceof",
  S108: "A lambda's comma operator",
  S109: "A lambda's spread … outside an array literal",
  S110: "A lambda's var",
  S111: "A lambda's arrow that is not a call argument (a closure)",
  S112: "A lambda's for loop with no condition",
  S113: "A lambda's computed object key",
  S114: "A lambda's default value in a parameter or pattern",
  S116: "A lambda's loose == or != (a warning), except against a null literal",
});
