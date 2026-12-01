// The pathological inputs, in a process of their own: a parser that backtracks without end never returns, and nothing
// in the main process could stop it. Usage: node pathological.js <leg dir>. Writes one JSON line per event to stdout:
// { loaded }, { start: <case> }, { done: <case>, ms, problem }. The parent (leg.js) kills it when a case outlasts its
// budget. A leg's own code runs here, through the kit's session, and nowhere else.

import { PATHOLOGICAL } from "./spec.js";
import { loadLeg, openPlay } from "./load.js";

const say = (/** @type {unknown} */ o) => process.stdout.write(`${JSON.stringify(o)}\n`);

const { loaded, diagnostics } = await loadLeg(process.argv[2]);
if (!loaded?.composed) { say({ failed: diagnostics.map((d) => d.message).join("; ") || "the leg did not load" }); process.exit(0); }
const play = openPlay(loaded);
if (play.problem) { say({ failed: play.problem }); process.exit(0); }
say({ loaded: true });
const ownGrammar = play.controls.grammar.decl.value;
const max = play.controls.source.decl.max ?? 256;
for (const c of PATHOLOGICAL) {
  say({ start: c.name });
  const began = Date.now();
  play.send("grammar", c.grammar ?? ownGrammar);
  play.send("source", c.source(max));
  const ms = Date.now() - began;
  const r = play.read();
  const stopped = play.stopped();
  /** @type {string | null} */
  let problem = null;
  if (stopped) problem = `the part stopped (${stopped.code}: ${play.session.page.run.diagnostics.findLast((/** @type {any} */ d) => d.severity === "error")?.message ?? "no message"})`;
  else if (c.name === "deep parentheses" && !(r.ok && r.value === 1)) problem = `parsed ${r.parsed}, ok ${r.ok}, value ${r.value}; expected 1`;
  else if (c.name === "a long sum" && !(r.ok && r.value === 1 + Math.min(1000, Math.floor((max - 1) / 2)))) problem = `parsed ${r.parsed}, ok ${r.ok}, value ${r.value}`;
  else if (c.name === "nothing but unmatched brackets" && r.parsed) problem = "unmatched brackets parsed";
  say({ done: c.name, ms, problem });
}
process.exit(0);
