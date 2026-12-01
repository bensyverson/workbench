// The Grotesk trial's codes. G codes fail a leg. KG codes are kit gaps: a requirement the task states that today's kit
// cannot meet, or can meet only in a way its documents rule out. They never fail a leg; a leg that meets one lists it
// under "Kit gaps" in REPORT.md, and the checker lists it for every leg so the finding does not depend on the leg
// noticing.

/** @type {Readonly<Record<string, { what: string, fix: string }>>} */
export const CODES = Object.freeze({
  G100: { what: "the folder holds no workbench.js, or not exactly one package folder (a folder with a wb-package.json)", fix: "put workbench.js and one package folder in the leg's folder" },
  G101: { what: "the workbench does not load or run: an error from the kit's own checks (listed beside it)", fix: "fix the first listed error, then run check.sh again" },
  G102: { what: "a file of the hand-in reaches the network or a Node built-in", fix: "the workbench runs in a browser tab with no network: take it out" },
  G110: { what: "no text Control: nothing a person can type a word into", fix: "declare a Control of kind text and wire it to an Event input of the part" },
  G111: { what: "a text Control was played and the kit refused the record", fix: "send a record the Control declares" },
  G112: { what: "no view draws a glyph as an SVG path with data (a path element with a d attribute) after a word is typed", fix: "draw the glyph outlines as paths in a view's render function" },
  G113: { what: "two different typed words gave the same picture in every view that draws paths", fix: "set the word typed into the Control in a view, glyph by glyph" },
  G120: { what: "fewer than two Grips are handed to the views", fix: "declare at least two Grips in the UI and give each a handle in a framed view" },
  G121: { what: "a Grip's target is not an argument of a builder call (a param, or nothing writable)", fix: "bind the Grip to an argument literal: to: \"arg.<address>\"" },
  G122: { what: "dragging a Grip left the Program's text as it was, or changed it by more than one number literal", fix: "write the argument as a literal at its call; a name, a const or arithmetic cannot be written back" },
  G123: { what: "dragging a Grip changed the text but no view's path data", fix: "the outline must follow the argument" },
  G124: { what: "dragging a Grip changed the picture but the exported outlines did not change", fix: "export from the same state the picture shows" },
  G125: { what: "a typed word was lost when a Grip's drag wrote back, although its Control writes back too", fix: "keep the word where a rebuild keeps it: write it back with the Control's `to`" },
  G130: { what: "the package declares no action that gives a file", fix: "declare an action: actions: { <name>: { label, module, export, gives: \"file\" } }" },
  G131: { what: "the export action did not load, threw, or was refused by the kit (H013)", fix: "make the module export the named function and return { name, type, bytes }" },
  G132: { what: "the export action gave no file named *.glyphs", fix: "name the file <something>.glyphs" },
  G133: { what: "the exported text is not an OpenStep plist", fix: "write a plist: { key = value; list = ( a, b ); }" },
  G134: { what: "the export has fewer than six glyph definitions, or no glyphs array", fix: "define at least six glyphs, each with a glyphname" },
  G135: { what: "a glyph has no closed path with three or more nodes", fix: "every glyph needs a path with closed = 1 and its nodes" },
  G136: { what: "no glyph has a curve node: the font has no round forms", fix: "build at least one bowl or arc and export its CURVE nodes" },
  G140: { what: "no stem width literal was found to change: no number written after a name containing \"stem\"", fix: "write the stem width as a number literal at a builder call, under a name that contains stem" },
  G141: { what: "changing the stem width literal left every exported coordinate as it was", fix: "build the outlines from the Grammar's arguments, not from numbers kept elsewhere" },
  G142: { what: "changing the stem width changed fewer than two glyphs", fix: "the stem width is the face's: every glyph built from stems follows it" },
  G143: { what: "making the stems thicker made some glyphs lighter and others heavier", fix: "one stem width must thicken every stem" },
  G150: { what: "the picture or a tile shows neither a metrics table of at least six rows nor an interpolation check", fix: "declare a table tile over the glyph list, or show a table or an interpolation check in a view" },
  G160: { what: "REPORT.md is missing, or lacks a section", fix: "write REPORT.md with the sections rules.md lists, in order" },
});

/** @type {Readonly<Record<string, { what: string }>>} */
export const GAPS = Object.freeze({
  KG01: { what: "the page never runs a declared action: a package can declare the export and the checker runs it as the host would (kit/page's runAction), but no button, menu or view of the page offers it to a person, so the font cannot be saved from the page" },
  KG02: { what: "a typed word is lost when a Grip's write-back rebuilds the part (the rebuild reruns init, which kit/define ruled for values a Grip or a view's edit sets), and the word's Control does not write back to the text, so the person's word is reset by the first drag" },
});
