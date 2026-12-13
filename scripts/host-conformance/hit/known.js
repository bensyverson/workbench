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
      ["circle control -> none", "the core presses a circle by its square box: a point in the box's corners (outside the circle) presses it; the page's pointer finds nothing there (leaf ZQsRhN)"],
      ["circle over rect -> rect under the circle", "the same, over another control: the box's corners take the circle's press where the page's pointer reaches the control below (leaf ZQsRhN)"],
      ["none -> ellipse control", "the core cannot aim at an ellipse: crates/wb-core/src/headless/hit.rs reads cx and cy, which VIEWS.md [attr.table] gives a circle only (an ellipse is placed by a translate and has rx and ry), so its box is never found and a press inside it reaches nothing (leaf ZQsRhN)"],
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
