// Disagreements the first run found between the core's press and the browser's pointer, recorded so the prerelease suite stays
// green while a leaf holds the fix. Keyed by fixture, then by the pair of answers (`<what the core presses> -> <what the browser
// reaches>`, each by the scene's description of the control, `none` for no control). A record is stale the moment no point shows
// it: the test then fails naming the record, so it is deleted with the fix. `WB_HIT_STRICT=1` ignores the records (the findings
// red). The core's own 12 px aim is not recorded here: it is documented, and compare.js accounts for it.

/** @type {ReadonlyMap<string, ReadonlyMap<string, string>>} */
export const KNOWN = new Map([
  [
    "round",
    new Map([
      ["under an outline -> none", "the core models no stroke: a stroke-only circle drawn over a control covers nothing there, while the page's pointer hits its line, so the control is pressed under a ring where nothing is (the outline has no gesture; leaf ZQsRhN)"],
    ]),
  ],
  [
    "stack",
    new Map([
      ["top right -> none", "a `send` control in a `hits: .marked` layer is pressed by the core and unreachable in the page: host.css gives a `.wb-hits-marked` layer pointer-events none except [wb-grip], [wb-drag], [wb-control], [wb-param], [wb-edit], [wb-over], native controls and tabindex, and a `send` element carries none of them (computed pointer-events none on the element). A person's click on it does nothing"],
      ["top middle -> none", "the same for a second `send` control of the `.marked` layer"],
    ]),
  ],
]);
