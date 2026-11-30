// The view checks' codes (W: a web view's markup or its panel). A table of its own while `render` is a prototype
// (project/2026-11-29-view-contract-draft.md, "The next iteration"). A panel's structural mistakes are kit/panel's (G).

export const VIEW_CODES = Object.freeze({
  W001: "A view's render or a panel's layout threw for a snapshot of the run or a preview: both are total, so guard what may be empty",
  W002: "A view's render returned something that is not a string of markup, or a panel's layout something that is not a ui node",
  W003: "A view's markup is not well formed: a tag left open, an attribute with no quoted value, a bare < or & (kit/view's markup rules)",
  W004: "An enabled Grip in the snapshot has no handle in the view's markup, so nobody can drag it",
  W005: "A gesture attribute or a panel's send names a Grip, a Control, a field of a Control's record or a param the view's part does not declare; or a part's view acts, which only a tool's may; or a tool's view sends a control, a param or an edit (it has no part), or an act its tool does not declare or there is none of",
  W006: "A view's render or a panel's layout is not pure: the same snapshot gave different markup or boxes twice",
  W007: "A gesture attribute that cannot be read (a wb-value that is not JSON, a wb-at that is not a point, one written twice in two letter cases), markup the frame rule cannot land (no single <svg> root, a <text> in frame units, a wb-at in a view with no frame), or an HTML element named in upper case, which the shell would make an unknown element",
  W008: "A view's module has no `render` export, or a panel's no `layout` export, that is a function",
  W009: "A gesture or a panel's send can send what the host refuses, judged by the host's own event-time checks on every event it can send (a panel's slider: each step of its range, or any number in it with no step; a tool's act: its with is not the action's shape): a click's wb-value; each value a bound input can hold (a select's options, a radio's value, a range's steps, a number input's min and max, a text as long as its maxlength allows), with the record's other fields from wb-value",
  W010: "A bound native input whose values the check cannot list, so it cannot be judged: a type no person changes (hidden, submit, reset, button, image) or a file input, whose value is the browser's; or a check of the view that threw, which a host lists so that a view nobody could check does not read as one that passed",
  W011: "A panel's previews cannot be read: they are an object of states by name, each with its sample snapshot and, if it likes, its size; or a tool's view has none, or one whose snapshot is not the facts the tool reads",
  W012: "A drag that needs a target (wb-drag) in markup where no wb-over completes its record, so it can never send",
  W013: "A warning: a view's drags can send more records than the check judges (2000), so it judged a sample, and says how many it left",
});
