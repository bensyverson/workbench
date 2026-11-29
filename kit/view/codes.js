// The render check's codes (W: a web view's markup). A table of its own while `render` is a prototype
// (project/2026-11-29-view-contract-draft.md, "The next iteration").

export const VIEW_CODES = Object.freeze({
  W001: "A view's render threw for a snapshot of the run: render is total, so guard what may be empty",
  W002: "A view's render returned something that is not a string of markup",
  W003: "A view's markup is not well formed: a tag left open, an attribute with no quoted value, a bare < or & (kit/view's markup rules)",
  W004: "An enabled Grip in the snapshot has no handle in the view's markup, so nobody can drag it",
  W005: "A gesture attribute names a Grip, a Control, a field of a Control's record or a param the view's part does not declare",
  W006: "A view's render is not pure: the same snapshot gave different markup twice",
  W007: "A gesture attribute that cannot be read (a wb-value that is not JSON, a wb-at that is not a point), or markup the frame rule cannot land (no single <svg> root, a <text> in frame units, a wb-at in a view with no frame)",
  W008: "A view's module has no `render` export that is a function",
  W009: "A native input bound to a Control lets through a value the host refuses: its min and max are wider than the Control's range or missing, or a text input's maxlength is over the Control's max or missing",
});
