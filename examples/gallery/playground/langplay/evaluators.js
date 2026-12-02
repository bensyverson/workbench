// Which evaluator a language has. A language with none (the blank one) only parses.
import { evaluateCalc } from "./eval-calc.js";
import { evaluateLisp } from "./eval-lisp.js";
import { evaluateJson } from "./eval-json.js";
import { evaluateLogic } from "./eval-logic.js";
import { evaluateBf } from "./eval-bf.js";

const EVALUATORS = { calc: evaluateCalc, lisp: evaluateLisp, json: evaluateJson, logic: evaluateLogic, bf: evaluateBf };

export const hasEvaluator = (language) => Object.hasOwn(EVALUATORS, language);

export function evaluate(language, root, text) {
  return EVALUATORS[language](root, text);
}
