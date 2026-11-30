// The kit's pieces: small components written with the nodes alone. A panel calls them as `ui.piece.<name>(…)`, or
// copies one into its own file and calls it as `<name>(ui, …)`; this file imports nothing so that a copy works.

/** @import { ColorName, GivenProps, PanelNode, Size, Tone } from "./panel.js" */
/** @typedef {import("./ui.js").Ui} Ui */
/** @typedef {string | number | boolean | PanelNode | null} Content  a node is placed as it is; null leaves its place empty */
/**
 * One column of a table. `maxLines` says a cut of its strings is meant, after that many lines.
 * @typedef {{ label: string, width: Size, align?: "start" | "center" | "end", maxLines?: number }} Column
 */

/**
 * A bold title over a line, with an optional note at the other end.
 * @param {Ui} ui
 * @param {string} title
 * @param {{ note?: string | number }} [options]
 * @returns {PanelNode}
 */
export function heading(ui, title, { note } = {}) {
  return ui.row({ gap: 8, pad: [2, 0], line: "bottom" },
    ui.text(title, { bold: true, width: "fill" }),
    note === undefined || note === "" ? null : ui.text(String(note), { color: "dim" }));
}

/**
 * A short outlined word.
 * @param {Ui} ui
 * @param {string | number} label
 * @param {{ tone?: Tone }} [options]
 * @returns {PanelNode}
 */
export function badge(ui, label, { tone } = {}) {
  return ui.row({ width: "fit", pad: [0, 4], line: true },
    ui.text(String(label), { bold: true, color: /** @type {ColorName} */ (tone ?? "dim") }));
}

/**
 * A label, and a value at the other end.
 * @param {Ui} ui
 * @param {string} label
 * @param {Content} value
 * @param {GivenProps} [props]  the row's: `key`, `send`, `background`
 * @returns {PanelNode}
 */
export function field(ui, label, value, props = {}) {
  return ui.row({ gap: 8, justifyContent: "space_between", ...props },
    ui.text(label, { color: "dim" }),
    typeof value === "object" ? value : ui.text(String(value), { width: "fill", align: "end" }));
}

/**
 * What a list shows with nothing in it.
 * @param {Ui} ui
 * @param {string} message
 * @returns {PanelNode}
 */
export function empty(ui, message) {
  return ui.col({ pad: 8 }, ui.text(message, { color: "dim", wrap: true, width: "fill", align: "center" }));
}

/**
 * Items top to bottom in a box that scrolls; it scrolls only where every box around it has a height of its own.
 * @template T
 * @param {Ui} ui
 * @param {T[]} items
 * @param {(item: T, index: number) => PanelNode | null} item  give each node a `key`
 * @param {{ empty?: string, gap?: number }} [options]
 * @returns {PanelNode}
 */
export function list(ui, items, item, { empty: message = "Nothing here.", gap = 4 } = {}) {
  if (!items.length) return empty(ui, message);
  return ui.col({ height: "fill", scroll: true, gap }, ...items.map((each, i) => item(each, i)));
}

/**
 * Columns that line up, under a header that stays while the rows scroll.
 * @template T
 * @param {Ui} ui
 * @param {Column[]} columns
 * @param {T[]} items
 * @param {(item: T, index: number) => { cells: Content[] } & GivenProps} row  one cell a column; the rest are the gridRow's props
 * @param {{ empty?: string }} [options]
 * @returns {PanelNode}
 */
export function table(ui, columns, items, row, { empty: message = "Nothing here." } = {}) {
  if (!items.length) return empty(ui, message);
  /** @param {Content} value @param {Partial<Column>} column */
  const cell = (value, { align, maxLines }) =>
    typeof value === "object" ? value : ui.text(String(value), { width: "fill", align, maxLines, wrap: maxLines !== undefined && maxLines > 1 ? true : undefined });
  return ui.col({ height: "fill", scroll: true },
    ui.grid({ columns: columns.map((c) => c.width), gap: 6, pad: [0, 4] },
      ui.gridRow({ header: true, line: "bottom" },
        ...columns.map((c) => ui.text(c.label, { width: "fill", align: c.align, color: "dim" }))),
      ...items.map((each, i) => {
        const { cells, ...props } = row(each, i);
        // A cell past the last column is for the grid to refuse.
        return ui.gridRow(props, ...cells.map((value, at) => cell(value, columns[at] ?? {})));
      })));
}
