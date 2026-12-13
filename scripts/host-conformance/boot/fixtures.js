// The workbenches the boot test bundles into a page and runs in both browsers. Paths are from the repository root. `panes` are the
// views compared (`wb run`'s `print pane=<name>` against the page's DOM for the tab titled `<name>`).

/**
 * @typedef {{
 *   name: string,
 *   bench: string,
 *   packages: string[],
 *   panes: string[],
 *   why: string,
 * }} Fixture
 */

/** @type {readonly Fixture[]} */
export const FIXTURES = [
  {
    name: "numeric",
    bench: "scripts/host-conformance/boot/fixtures/numeric.bench",
    packages: [],
    panes: ["board"],
    why: "u64 and i64 wrapping, saturating and checked arithmetic, shifts, f64 chains through Bench's own math, f32 rounding at each step, NaN, infinity and signed zero: the numeric corners of a wasm engine",
  },
  {
    name: "roastery",
    bench: "examples/data-desk/roastery.bench",
    packages: ["examples/data-desk/packages/datadesk"],
    panes: ["charts"],
    why: "a non-game workbench: a table pipeline (join, group, sum, mean) drawn as charts, so its SVG numbers are the core's float formatting reaching the DOM",
  },
  {
    name: "epidemic",
    bench: "examples/epidemic/epidemic.bench",
    packages: ["examples/epidemic/packages/epidemic"],
    panes: ["curves", "summary"],
    why: "a non-game simulation: 160 days of an outbreak stepped in f64 at load, drawn as curves",
  },
];
