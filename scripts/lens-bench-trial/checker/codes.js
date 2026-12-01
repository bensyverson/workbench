// The trial's own violation codes, one line each. The README's table says the same; test/codes.test.js holds the two
// together. Every K, U, L, S, H, N, W and LOAD diagnostic is the kit's or the host's, not listed here.
// The T2xx range is this harness's; the frozen scripts/lens-trial used T1xx, and no number here repeats one there.

export const CODES = Object.freeze({
  T200: "the folder holds no package folder, or more than one",
  T201: "the manifest's examples lack examples/double-gauss.js or examples/sonnar.js",
  T202: "an example has no finite number on a value output named efl or bfl",
  T203: "efl differs from the checker's trace of the published prescription by more than 0.5% of the traced EFL",
  T204: "bfl likewise (the same tolerance, in mm)",
  T205: "no workbench.js, or it did not build",
  T206: "no part of the glue is of the package's Dialect",
  T207: "the glue's page tree has no tabs holding two views of the package",
  T208: "the glue's page tree has no split",
  T209: "the glue's page tree places no Controls panel (the generated controls view, or a panel view of the package)",
  T210: "the package holds no JSON data file with the glass codes the two prescriptions use",
  T211: "the glass catalog is not read from the data file: scaling its numbers changed neither efl nor bfl",
  T212: "the UI declares fewer than two render views",
  T213: "the UI declares no Grip, or no view is handed an enabled one",
  T214: "dragging each Grip in its view changed neither the EFL nor what the views are handed",
  T215: "no view besides the cross-section draws an x/y chart: too few points, or no svg",
  T216: "the chart has no axes or no labels",
  T217: "the chart does not change when a Grip is dragged or a Control is played",
  T218: "the example's Program declares no param named sensor",
  T219: "changing the sensor param changed neither the EFL nor what the views are handed",
  T220: "no Control changed what the views are handed when played",
  T221: "a module reaches the network or uses a Node built-in",
  T222: "the kit's generated fuzzer found a failure",
  T223: "the two lenses' charts are the same markup, so the chart is not computed from the lens",
});
