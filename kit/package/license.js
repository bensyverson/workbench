// The manifest's `license`: the syntax of an SPDX license expression. The kit carries no SPDX list, so any
// identifier of the right shape passes.

/** The file at a package's root that holds the text of the license it declares. */
export const LICENSE_PATH = "LICENSE";

const ID = /^[A-Za-z0-9.-]+$/;
const OPERATOR = /^(and|or|with)$/i;

/** @param {string} token */
const isId = (token) => ID.test(token) && !OPERATOR.test(token);
/** A license: an identifier, one with `+` ("or later"), or a LicenseRef. @param {string} token */
const isLicense = (token) => (token.startsWith("LicenseRef-") ? isId(token) && token !== "LicenseRef-" : isId(token.replace(/\+$/, "")));

/**
 * Whether `text` is an SPDX license expression. A loop, not a descent, so deep parentheses cannot overflow the stack.
 * @param {string} text
 */
export function isLicenseExpression(text) {
  let depth = 0;
  /** What may come next: an operand; after one, an operator; `exception` only after WITH; `license` allows WITH. */
  let expect = /** @type {"operand" | "license" | "group" | "exception"} */ ("operand");
  for (const token of text.match(/[()]|[^ ()]+/g) ?? []) {
    if (expect === "operand") {
      if (token === "(") depth++;
      else if (isLicense(token)) expect = "license";
      else return false;
    } else if (expect === "exception") {
      if (!isId(token) || token.startsWith("LicenseRef-")) return false;
      expect = "group";
    } else if (token === "AND" || token === "OR") expect = "operand";
    else if (token === "WITH" && expect === "license") expect = "exception";
    else if (token === ")" && depth > 0) {
      depth--;
      expect = "group";
    } else return false;
  }
  return depth === 0 && (expect === "license" || expect === "group");
}
