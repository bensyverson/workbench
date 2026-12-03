// The workbench check's codes: S… is a mistake in a workbench that its shapes and handles cannot say (those are B
// codes: B002, B003, B004, B005, B006, B020). Each about a wire or an edge names both sides. The numbers are the seams
// draft's, and a retired one is not used again: S101, S103, S104, S120; the four codes that judged a picture (the S4 numbers
// below S405). S301, a handle read as a value, is kit/define's.

/** Each code and what it means; the tests check that every one has a failing case. */
export const WORKBENCH_CODES = Object.freeze({
  S102: "A workbench call that fits its shape and is still wrong: a workbench name that is not lowercase letters, digits and -, a part named page or as a generated view is, a part that is itself a workbench, any option on a param wire, overflow on a value wire, or a second .wireEach for one family, a .hide of an input no Control plays or that a wire from the page feeds, or a second .hide of one input",
  S111: "A page Control no part's UI declares (listing the page's Controls); page.out[\"<part>.<control>\"] for a Control that part does not declare, or declares part-local (no input); or page.out.<control> into a part that does not declare it when only parts' own Controls have that name (listing their page names, page.out[\"<part>.<control>\"])",
  S112: "An input or a param wired twice",
  S113: "A required input with no wire. For a package example run alone (a preset, a package test) it is a warning, and the input reads its seam type's zero; a type with no zero (an enum, a record holding one) is still refused",
  S114: "A part wired to itself",
  S115: "A cycle of wires with no wire in it marked { delay: true } (names the loop)",
  S116: "A reliable Event wire whose queue can hold more records at one consumer step than the consumer's runtime takes (from the two clocks and the producer's per-step max): names both sides and the fixes, raise the max, { keepLast: n } on the input, or { overflow } on the wire; with { overflow: \"keepLast\" | \"keepFirst\" } on the wire it is a warning naming the policy, and on a page wire with no policy a warning naming the fold into the latest held state",
  S117: "A param wire from the part's own output, or a loop of param wires alone: each rebuild would change the output that sets the next (names the loop)",
  S118: "A warning: a param wire fed by a part that steps at a rate (a tick or frame clock): each change of the value rebuilds the param's part if build-time code reads it",
  S119: "Two parts share one Control name (a wire from page.out.<control> into each) and their UIs declare it differently (both parts and both declarations named): one name is one Control on the page. A part's own Control, <part>.<control> on the page, never clashes",
  S121: "A warning: two different Controls bind one KeyboardEvent code, both taken by wires the file writes, or both declared by one part's package; the first declared takes the key",
  S122: ".clock(\"audio\"), which is designed and not built",
  S123: ".clock(\"none\") and a part that must tick (its runtime's clock is a tick or a frame clock): a run with no clock steps only when an input arrives, so the part would never step on its own; one diagnostic per such part",
  S124: "A member both wired and left: a .wire starts from a member of a `to` family that a .leave also names",
  S125: ".leave of something that is not a member of a `to` family (a port, a member of an `each` family)",
  S126: "A warning: a member of a `to` family that no .wire starts from, no .wireEach covers and no .leave names, so what its Program says is sent is neither delivered nor left (names the three lines that would cover it)",
  S127: "A warning: .wireEach of a family with no member, which wires nothing",
  S128: "A part whose runtime's clock(record) cannot be read for the record it built: it throws, returns something other than { tick: seconds }, { frame: true } or { demand: true }, or gives a tick that is no simple fraction of a second. No run of the workbench could be made of it",
  S129: "Two Controls of different parts, or a part's own and its share of the same name, claim one KeyboardEvent code and at least one is played from the page automatically (no wire feeds its input): names both and asks to share them, to .hide one, or to write each automatic one's own wire, which accepts S121",
  S130: "A warning: a wire from the page that says only what happens without it (a part's own Control, or a shared name that reaches that one input and nothing else, into that Control's input, with no option): delete it. A wire a key clash asked for is not one, nor one whose deletion would change what another wire means",
  S201: "Seam kinds differ: an Event into a value input, a record into a scalar, a rate into a non-rate",
  S202: "A record field the consumer takes and the producer lacks, or one of another kind (names the field, both sides); a field the producer has and the consumer does not take is dropped on the wire, not an error",
  S203: "An enum the consumer does not accept",
  S204: "A list longer than the consumer's max",
  S205: "A rename that names a field the producer's record lacks or the consumer's does not take (with a did-you-mean), maps two fields to one, or renames into a field the producer already has; or a rename on a wire that carries no record",
  S206: "A warning: a wire that builds drops a producer field the consumer does not take and gives a consumer field its default, and the two fields' seams are compatible and any frames they are measured in are joined by a frame path; says what the wire will do, and offers a constant (set) and a rename alike, since a field of the same kind may not mean the same",
  S207: "A wire constant (set) that names a field the consumer's record does not take (with a did-you-mean), gives a value that does not fit the field's seam, or sits on a wire with no record into its input or with a list's items",
  S208: "A wire constant (set) on a field the producer's record also sends: a set never overrides",
  S251: "Tagged on both sides, no frame path",
  S252: "Tagged on one side only",
  S253: "Two frame paths disagree (names both, and the edges on each)",
  S254: "A quantity across a non-uniform scale",
  S255: "A point into a vector, or a vector into a point",
  S256: "\"fit\", \"stretch\" or an anchored edge with a frame that has no extent, or \"fit\" or \"stretch\" with dims that differ; in a run, a re-plan after a rebuild whose derived edge lost an extent",
  S257: "An edge that fits its shape and is still wrong: a scale of 0, the wrong number of axes, or two frames of different dims, or of one part, related by .edge (a wrong key or word is B004)",
  S405: "What a shape cannot say of the page tree: a view or a generated view placed twice, a part with no views placed inside a tree, a stacked view with no frame or a frame that is not 2-D (every other fault of a tree is B004)",
});
