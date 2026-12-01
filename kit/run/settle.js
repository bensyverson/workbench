// What makes "if this input were put in force now, would the run take it?" answerable (the judging-an-edit design,
// project/2026-11-29-judging-an-edit-draft.md). A run is *settled* for an at-once stamp when no logged input stamped at
// or before it waits and no instant comes before it. The scheduler settles itself where it can (after step's instant;
// inputNow runs up to the stamp before it logs an input the judge takes); a question of a run that is not settled answers on a fork: the
// run settles, answers, and is put back as it was. There is one apply path and one restore: a fork takes a checkpoint
// and restores it as a rewind does, then puts back what a rewind changes on purpose (the log, run.T, the checkpoints,
// the next-instant scan) and the Kernel globals exactly. What it applied was applied apart from the judge's kept
// records and answers.

import { cmp, qText } from "../define/rational.js";
import { canonical } from "../build/index.js";
import { RunError } from "./codes.js";

/** @import { Q } from "../define/rational.js" */
/** @import { Part } from "./part.js" */
/** @import { Entry } from "./log.js" */
/** @import { Place } from "./instants.js" */
/** @import { RunState } from "./scheduler.js" */

/** The most forked answers kept before they start over: a bound, not a tuning. */
const ASKED_MAX = 65536;

/**
 * @param {object} deps
 * @param {RunState} deps.s @param {Place} deps.at @param {Part[]} deps.parts @param {Entry[]} deps.inputs  the log
 * @param {ReturnType<typeof import("./next-instant.js").createNextInstant>} deps.scan
 * @param {ReturnType<typeof import("./checkpoints.js").createCheckpoints>} deps.checkpoints
 * @param {ReturnType<typeof import("./param-judge.js").createParamJudge>} deps.judge
 * @param {ReturnType<typeof import("./later.js").createLater>} deps.later
 * @param {() => Q | null} deps.comingInstant  the next instant as the log through the next input to apply makes it
 * @param {() => void} deps.applyAhead  applies the next input ahead of the next instant
 * @param {(T: Q) => void} deps.applyInputs  applies the inputs that go inside the instant `T`
 * @param {(T: Q) => unknown} deps.instant
 */
export function createSettler({ s, at, parts, inputs, scan, checkpoints, judge, later, comingInstant, applyAhead, applyInputs, instant }) {
  const { nextInstant } = scan;
  /** Forked answers, kept while the run and the log stand where they did (`stand`). @type {Map<string, RunError | null>} */
  const asked = new Map();
  let stand = "";

  /** After an instant, the inputs it stamped (a param wire's) and any the log still holds at or before it. */
  function settleInstant() {
    while (at.lastT && s.cursor < inputs.length && cmp(inputs[s.cursor].T, at.lastT) <= 0) applyAhead();
  }

  /** @param {Q} S */
  function settled(S) {
    const e = inputs[s.cursor];
    if (e && cmp(e.T, S) <= 0) return false;
    const T = nextInstant();
    return !T || cmp(T, S) >= 0;
  }

  /**
   * Runs every instant before the stamp `S` and applies every input stamped before it, and nothing stamped `S`: what a
   * replay does whatever is logged at `S`, so a run may be left here and moved on. An input at `S` applied from here
   * could change a clock and lose the instant at `S`, which a replay picks before it applies that stamp's inputs.
   * @param {Q} S
   */
  function approach(S) {
    for (;;) {
      const T = comingInstant();
      const e = inputs[s.cursor];
      if (e && cmp(e.T, S) < 0 && (!T || cmp(e.T, T) < 0)) applyAhead();
      else if (T && cmp(T, S) < 0) instant(T);
      else return;
    }
  }

  /**
   * For a fork only: the run as an input logged at the at-once stamp `S` finds it, every input that comes before it
   * applied. The instant at `S` is not run (the input applies inside it, before its steps), unless a param wire's input
   * stamped `S` waits (a run from a log): that one applies only after the instant, and so does an input logged after
   * it, so the instant is run and what waited behind it is applied. None before `S` is left to the judge to see, whatever
   * clock an input applied at `S` gave. @param {Q} S
   */
  function settle(S) {
    approach(S);
    for (;;) {
      const T = comingInstant();
      if (T && cmp(T, S) === 0) break;
      const e = inputs[s.cursor];
      if (!e || cmp(e.T, S) > 0) return;
      applyAhead();
    }
    applyInputs(S);
    const held = inputs[s.cursor];
    if (held?.wire && cmp(held.T, S) === 0) applyHeld(S);
    else at.floor = S;
  }

  /**
   * Runs the instant at `S` and applies what the log held behind it. What the instant's own wires add goes after an
   * input logged now, so it is taken off the log, which the fork puts back. @param {Q} S
   */
  function applyHeld(S) {
    let held = 0;
    while (s.cursor + held < inputs.length && cmp(inputs[s.cursor + held].T, S) <= 0) held++;
    const length = inputs.length;
    instant(S);
    inputs.splice(s.cursor + held, inputs.length - length);
    while (held--) applyAhead();
  }

  /** What of the run a call that is taken back must put back, as it stands now. */
  function save() {
    // settling, and an input put in force at once, add to the log only at or after the cursor (a param wire's inputs
    // too), so what comes before it stands
    return {
      cp: checkpoints.snapshot(), now: s.now, changes: s.changes, from: s.cursor, tail: inputs.slice(s.cursor), checkpoints: checkpoints.list.length,
      scan: scan.save(), globals: parts.map((p) => ({ compiled: p.compiled, current: p.compiled.globals.current })),
    };
  }

  /** @param {ReturnType<typeof save>} was */
  function restore(was) {
    checkpoints.restore(was.cp);
    // one at a time: a run made from a log can have more ahead than a call can take as arguments
    inputs.length = was.from;
    for (const e of was.tail) inputs.push(e);
    checkpoints.list.length = was.checkpoints;
    s.now = was.now; s.changes = was.changes;
    scan.restore(was.scan);
    // a restore sets each part's globals from what its state was committed under; this puts back what they were
    for (const g of was.globals) g.compiled.globals.current = g.current;
  }

  /**
   * `fn`'s answer on the run settled to `S`, the run then as it was before the call.
   * @template R @param {Q} S @param {() => R} fn @returns {R}
   */
  function fork(S, fn) {
    const was = save();
    try {
      return judge.apart(() => { settle(S); return fn(); });
    } finally {
      restore(was);
    }
  }

  /**
   * `fn` run on the run itself, and what it did kept only when `took` says so of its answer: otherwise, and when it
   * throws, the run, its log and its later history are as they were before the call.
   * @template R @param {() => R} fn @param {(answer: R) => boolean} took @returns {R}
   */
  function attempt(fn, took) {
    const was = save();
    const ahead = later.save();
    let kept = false;
    try {
      const answer = fn();
      kept = took(answer);
      return answer;
    } finally {
      if (!kept) {
        restore(was);
        later.restore(ahead);
        // what was learned on the way is of a run that is no more
        judge.forget();
        asked.clear();
      }
    }
  }

  /**
   * A question about the param input `e`, put in force at once on a run that is not settled for it: `fn`'s answer on a
   * fork, asked once per value while the run and the log stand (a view's check asks about every value at every frame).
   * @param {Entry} e @param {() => RunError | null} fn @returns {RunError | null}
   */
  function ask(e, fn) {
    const now = `${s.changes} ${s.cursor} ${inputs.length} ${qText(e.T)}`;
    if (now !== stand || asked.size >= ASKED_MAX) { asked.clear(); stand = now; }
    /** @type {string} */
    let key;
    // a value that is no plain data (a bigint, a cycle) has no key: it is asked every time
    try { key = `${e.part}\n${e.name}\n${e.wire ?? ""}\n${canonical(e.value)}`; } catch { return fork(e.T, fn); }
    let answer = asked.get(key);
    if (answer === undefined) asked.set(key, (answer = fork(e.T, fn)));
    return answer && new RunError(answer.diagnostics);
  }

  return { settleInstant, settled, approach, fork, attempt, ask };
}
