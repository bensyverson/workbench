// A run's codes: N… is something that happened while a composed workbench ran (the clocks draft's table, as ruled
// 2026-11-26). Each diagnostic carries the part (when it has one), the instant T and the revision. A composition the
// scheduler refuses to start comes back as a RunError holding its diagnostics (N006, and the workbench check's S116).

/** Each code and what it means; the tests check that every one has a case. */
export const RUN_CODES = Object.freeze({
  N001: "The run fell behind wall time and T slowed (how long, how much; written while it lasts, rewritten as it grows); also an input that keeps the last n records dropped some (counted), or records sent to a stopped part were dropped (counted in stats().stopped), or a wire's overflow policy, or a page wire's fold into the latest held state, dropped records a step could not take (counted in stats().overflow), or a delta page wire (a triggers or record Control's) carried records a step could not take over to the next steps, none dropped (counted in stats().carried)",
  N002: "A step returned a state that does not fit the Dialect's state (the checkState paths), pushed more records into an Event output than its runtime declares, or would take more from an Event input than it declares (each max is per member for a port family), or pushed into a member of a `to` family a record that does not fit the input the member names",
  N003: "A step or init kept memory outside its state: in any run, a field in the extensible state struct that the Program does not declare; in a development run, a step that changed the state it was handed, or gave another result on a second step on the same state",
  N004: "A step or init threw: the part stops, and the others run on with its last snapshot",
  N005: "A replay diverged from its record: a state hash differs at an instant, so something is not deterministic",
  N006: "A runtime's clock(record) is not { tick: seconds }, { frame: true } or { demand: true }",
  N007: "A composed record the workbench check would not have built (a hand-edited record): the record has no `frames` list, its `clock` is missing or is not \"display\" or \"none\", a wire's overflow is neither \"keepLast\" nor \"keepFirst\" (the workbench refuses it at `.wire`, B004), a wire's conversion has no `fromId` and `toId`, or a part entry carries a `layer` field (the part that drew several parts' pictures as one retired on 2026-11-29: the workbench stacks views, .show({ stack: […] })); refused at createRun",
  N008: "A param's value does not fit the param's declaration (its type, finite, min..max, options): a param wire's is not set and the part keeps its build, noted once per value; a param input's is refused when it is logged if it fits no record that can be in force at its stamp (run.input throws a RunError, and the run is unchanged), and otherwise is not applied when the record in force as it applies refuses it (noted)",
  N009: "An input names a part the workbench does not have: refused when it is logged (run.input throws a RunError, and the run is unchanged)",
  N011: "An in input addressed to an input the part does not have, to a value input, or to an Event input a wire feeds, or a control input addressed to any part but the built-in page: refused when it is logged (a RunError, and the run is unchanged)",
  N012: "An in input whose value does not fit the input's seam (a field missing that has no default, an unknown field, a value of the wrong type), a control input whose value does not fit its declared Control's seam or is outside the range the Control declares (a number's min and max, a text's max in code points): refused when it is logged (a RunError, and the run is unchanged)",
  N013: "A control input naming a Control the composed page lacks, or an input of a kind the log does not have because it retired (the pointer kind, 2026-11-29: what a person points at is a declared Control's record, logged as a control input; a log recorded earlier that holds one does not replay): refused when it is logged (a RunError, and the run is unchanged)",
  N014: "A run whose every stepping part is on a demand clock, with a delayed wire or a param wire into a demand part: the instants are the one at 0 and the outside inputs' stamps, so what the wire carries at one instant is read only at the next input's; a warning at createRun, naming the wires",
  N015: "A step or init that a CPU-tier Kernel's trap stopped (its step, depth or cell budget ran out, an item store or a `fromUtf16Codes` range fell outside its list, or a growable list overran a boundary's max): the part stops as for N004, and the message names the trap, the Kernel and the line",
  N016: "Something that needs a clock in a run whose composed record's clock is \"none\" (a run that steps only when an input arrives): a part whose runtime's clock is a tick or frame clock (createRun throws, naming the part and its clock), a rebuild to a record with such a clock (the rebuild fails and the part keeps its build), or a frame input (refused when it is logged: a RunError, and the run is unchanged)",
  N010: "A param input changes a param that build-time code reads, and the run was given no build(part, params) to rebuild the part with: refused when it is logged (a RunError), or, when only a rebuild logged before it made the param build-time, not applied (noted)",
  N020: "A build-time param rebuilt a part, and an argument edit (a rebuild input's override) can no longer be placed: its Program does not make that call, or makes another number of calls where it shares a line with others, so that edit is dropped: a warning, once for each",
  N019: "A member of a `to` family names an input that no part of the run has (a holder played alone, or composed without a Program it holds), so a record pushed into it is not checked against that input's seam nor filled with its defaults: a warning, at createRun or at the rebuild that adds the member",
  N018: "A step pushed to a name that is no member of a port family (events.<port>.<name>): the part stops, as past a max",
  N017: "A param input changes a param that build-time code reads, and the part does not build with the value, though it fits the param's declaration (the host's build(part, params) threw, its Program refusing the value, gave no record, or gave a record the run cannot put in force: it does not lower, its clock does not read, its re-plan fails, or its init throws or returns a state that does not fit): refused when it is logged (a RunError, and the run is unchanged) when what it would build under is what stands then; otherwise, and for a param wire's value, not applied as it applies (noted; a wire's once per value), the part keeping its params and its build",
});

/**
 * A run diagnostic. `T` is the instant as rational text ("19/8"), null before the first. `param` is on the note of a
 * param input that was logged and not applied (N008, N010, N017): the param it would have set, at the stamp `T`, so a
 * host that put the input in force can tell that it was not taken.
 * `port` is `<side>.<port>`, the port concerned (a member's, its family), and `member` the member's name (for N018,
 * the name pushed to that is none). `runtime` says what of the part's runtime it is about, which a host that holds the
 * runtime's file places it by: "max" the `events.<side>.<port>` it declares, "push" what the step pushes into `port`,
 * "init" or "step" that function. `fix` is the remedy. None of these is in a state hash or a build event.
 * @typedef {{ code: string, severity: "error" | "warning", message: string, fix?: string, part?: string, port?: string, member?: string, runtime?: "max" | "push" | "init" | "step", param?: string, T: string | null, revision?: number }} RunDiagnostic
 */

/** A run that cannot start, or an input it refuses: every diagnostic. */
export class RunError extends Error {
  /** @param {Array<{ code: string, message: string, part?: string }>} diagnostics */
  constructor(diagnostics) {
    super(diagnostics.map((d) => `${d.code} ${d.message}`).join("\n"));
    this.name = "RunError";
    this.diagnostics = diagnostics;
  }
}
