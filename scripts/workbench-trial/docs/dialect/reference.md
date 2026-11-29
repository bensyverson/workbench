# workbench 0.1.0

The language a workbench is written in. A workbench Program is one file. It builds each part's Program with that part's own package, hands the parts to the workbench, and says how they are wired, how their frames relate, what the page shows and what moves time. What these mean (seams, conversions, queue bounds, the clock, the codes) is in semantics.md.

```js
import { workbench, page } from "workbench";
import { <package> } from "<package>";

export default ($) => {
  const <part> = <package>("<part>")…;       // a part: a Program of a package, written as that package's README says
  return workbench("<name>")
    .clock("<source>")
    .part(<part>)
    .edge(<part>.frame.<frame>, <part>.frame.<frame>, <edge>)
    .wire(<part>.out.<output>, <part>.in.<input>, <options>)
    .wire(page.out.<control>, <part>.in.<input>)
    .stack("<node>", [<part>.view.<view>, <part>.view.<view>])
    .tabs("<node>", [<item>, <item>])
    .split("<node>", "<direction>", [<fraction>, <fraction>], [<item>, <item>])
    .show(<item>);
};
```

## The file

- It imports `"workbench"` and each package by its name, and nothing else.
- Its default export is a function that returns the workbench's chain, built synchronously. `$` is the function's parameter and holds nothing: a workbench has no params (each part keeps its own), and reading `$.<name>` is G305.
- `workbench("<name>")` opens the Program. `<name>` is lowercase letters, digits and `-`.
- The calls may come in any order: a wire may stand above the `.part` of the part it names, and a node above the nodes it holds.

## Parts and handles

- A part is the value a package's builder returns: `const <part> = <package>("<part>")…`. Its name is the name its own Program opens with, a JavaScript identifier, and no two parts share one (B002). `page` is the page's name and no part's (G105).
- `<part>.out.<output>`: a handle of one of the part's outputs.
- `<part>.in.<input>`: a handle of one of its inputs.
- `<part>.param.<param>`: a handle of a param its Program declares.
- `<part>.frame.<frame>`: a handle of one of its frames.
- `<part>.view.<view>`: a handle of a view its package's UI declares.
- `page.out.<control>`: a handle of a Control some part's UI declares. The page is built in: it needs no `.part`.
- A handle only names a thing. It is not a value: it is not compared, tested, read as a number or written as text. A place that takes a handle and is given text, or a handle of the wrong kind, is G101.

## Verbs

- `.part(<part>)`: hands a part to the workbench, once each. A handle of a part the workbench was not handed is B003; something that is not a part's Program is G108.
- `.clock("<source>")`: what moves the run's time, `"display"` (a display's frames; what a Program with no `.clock` call has) or `"none"` (the run steps only when an input arrives). At most once. See "The clock source" in semantics.md (S122, S123).
- `.wire(<output>, <input>, <options>)`: an output handle (a part's, or `page.out.<control>`) to an input handle or a param handle. `<options>` may be left out; its keys, each optional, are `rename: { <producer field>: "<consumer field>" }`, `set: { <consumer field>: <literal> }`, `delay: true` and `overflow: "keepLast" | "keepFirst"`. See "Wire options", "Invariants" and the S codes in semantics.md.
- `.edge(<frame>, <frame>, <edge>)`: relates a frame of one part to a frame of another. `<edge>` is `{ scale, offset }` (each a number for every axis, or a list of one per axis: a point `p` in the first frame is `p × scale + offset` in the second), `{ scale, anchor, offset? }` (an anchored edge: see "An anchored edge" in semantics.md), or `"fit"` (the first frame's extent into the second's, one scale, centered).
- `.stack("<node>", [<view>, <view>, …])`: a layout node of two or more views in one box, the first at the bottom. The box is the bottom view's frame extent; every other view is placed by the frame path from its own frame to the bottom one's, so its frame needs an edge to the bottom view's (S251). A stack holds view handles only (G103).
- `.tabs("<node>", [<item>, …])`: a layout node that shows one of its items at a time, each under a tab.
- `.split("<node>", "<direction>", [<fraction>, …], [<item>, …])`: a layout node with its items side by side. `<direction>` is `"row"` (left to right) or `"column"` (top to bottom); there is one fraction per item, each above 0, and they are relative sizes (G106).
- `.show(<item>)`: what the page shows. Once, and required (B005).

An `<item>` is a view handle, the name of a node this Program declares, or the name of a generated view: `"editor"`, `"diagnostics"`, `"controls"`, `"params"`, `"readouts"`, `"traces"`, `"state"` or `"text"`. A node's name is a JavaScript identifier, unique among the nodes (B002), and not a generated view's name (G105). A name that is neither a node nor a generated view is B003. A node may not hold itself (G109).

## Controls

- A part's package declares its Controls (its README lists them). A Control that is a part's own (it sets something of that one part) is playable with no wire.
- Any other Control is shared by name: it plays a part only when a wire carries it there, `.wire(page.out.<control>, <part>.in.<input>)`, one wire per part it is to reach. See "The page" and "What a view may play" in semantics.md.

## Codes

A diagnostic prints as `<file>:<line>: <code> <message>`, with a `fix:` line when there is one. `S` codes are in semantics.md. `B` codes are the builder's: B001 (no such method), B002 (a name declared twice), B003 (a name that was never declared), B004 (an argument of the wrong shape), B005 (a required call is missing). The workbench language's own:

| Code | When |
|---|---|
| G101 | a place was handed the wrong kind of handle, or text where a handle goes |
| G103 | a stack was handed something that is not a view handle |
| G105 | a part named `page`, or a node named like a generated view |
| G106 | a split's fractions: not one per item, or one that is 0 |
| G107 | `.frame(…)` was called: a workbench relates two frames with `.edge(…)` |
| G108 | `.part(…)` was handed something that is not a part's Program |
| G109 | a layout node holds itself |
| G300 | the file's own code threw (a misspelled part's name is JavaScript's error, at its line) |
| G301 | the default export is not a function, or did not return the workbench's chain |
| G305 | the file's code reads `$` |
