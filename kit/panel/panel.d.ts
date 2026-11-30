// The shared types of kit/panel (README.md). `PanelNode` is what a `layout` returns; `Box` is what the solver
// returns: plain data, so a page can draw it and a program can compare it.

export type Size = number | "fit" | "fill" | { fill: number };
export type ColorName = "paper" | "ink" | "dim" | "hair" | "shade" | "accent" | "good" | "warn" | "bad";
export type Tone = "accent" | "good" | "warn" | "bad";
export type Edge = "top" | "right" | "bottom" | "left";
export type Align = "start" | "center" | "end";
export type NodeType = "row" | "col" | "grid" | "gridRow" | "tabs" | "text" | "button" | "slider" | "meter" | "space";

/** What a press or a drag sends: data. A slider's leaves out the number it is dragged to. */
export type Send =
  | { control: string; value?: Record<string, unknown>; field?: string }
  | { param: string; value?: unknown }
  | { edit: string; value?: unknown }
  /** a tool's view only: an action on the Core, and its data */
  | { act: string; with: Record<string, unknown> };

export interface Props {
  width?: Size;
  height?: Size;
  key?: string | number;
  send?: Send;
  gap?: number;
  pad?: number | [number, number];
  justifyContent?: Align | "space_between";
  alignItems?: Align;
  background?: ColorName;
  line?: true | Edge | Edge[];
  scroll?: boolean;
  header?: boolean;
  color?: ColorName;
  bold?: boolean;
  wrap?: boolean;
  align?: Align;
  maxLines?: number;
  tone?: Tone;
  disabled?: boolean;
  min?: number;
  max?: number;
  value?: number;
  step?: number;
  columns?: Size[];
  labels?: string[];
}

/** The props as a layout writes them: `line: false` is no line, and a node keeps no `line` for it. */
export type GivenProps = Omit<Props, "line"> & { line?: boolean | Edge | Edge[] };

/** A structural mistake as it was made, before it has a place. */
export interface Issue {
  code: string;
  message: string;
  fix: string;
}

export interface PanelNode {
  type: NodeType;
  /** Only the props that passed. */
  props: Props;
  children: PanelNode[];
  /** A gridRow's cells by column; null is an empty cell. */
  cells: (PanelNode | null)[];
  /** A text's string or a button's label; "" otherwise. */
  text: string;
  issues: Issue[];
  /** Set on a copy a fix is tried on: the path of the node it was copied from. */
  origin?: string;
}

/** A structural mistake in a tree. */
export interface Diagnostic extends Issue {
  severity: "error";
  /** The node's place: `<node>/<node>[<index>]`; in a gridRow the index is the column. */
  path: string;
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** One line of text with the place of its top left, 15 px high. Draw it there; do not measure it again. */
export interface Line {
  text: string;
  x: number;
  y: number;
  w: number;
}

/** One label of a tabs strip: the area a person presses, and its text. */
export interface TabLabel extends Rect {
  label: Line;
}

/** A solved node. Places are pixels from the cell's top left, as if nothing were scrolled. */
export interface Box extends Rect {
  type: NodeType;
  path: string;
  /** The column of a gridRow's cell. */
  col?: number;
  props: Props;
  /** A text's whole string or a button's whole label. */
  text?: string;
  /** What shows of `text`, wrapped and cut. */
  lines?: Line[];
  /** A tabs box's labels. */
  strip?: TabLabel[];
  /** A grid's column widths. */
  columns?: number[];
  /** A scrolling box's content height, pad included. */
  content?: number;
  /** A tabs box holds every child, at one place; the host shows one at a time. */
  children: Box[];
}

export interface Cell {
  width: number;
  height: number;
}

export type ProblemKind = "overflow" | "clipped" | "empty" | "squeezed" | "unmeasured";

/** One fault of a layout at a size; a fault repeated across like boxes is one. */
export interface Problem {
  number: number;
  kind: ProblemKind;
  axis?: "wide" | "high";
  /** The worst of the boxes it is at. */
  path: string;
  /** Every box it is at. */
  paths: string[];
  detail: string;
  fix: string;
  /** Every box it is at is below what a scrolling box shows. */
  unseen: boolean;
}

export interface Solved {
  cell: Cell;
  root: Box;
  diagnostics: Diagnostic[];
}

export interface Inspected extends Solved {
  problems: Problem[];
}

/** Every send in a tree, for a check of the names against what a part declares. */
export interface SendSite {
  path: string;
  type: NodeType;
  send: Send;
  disabled: boolean;
  /** A slider's range: the numbers it can send. */
  range?: { min: number; max: number; step?: number };
}

/** A bitmap font: per code point, one number per row, the leftmost pixel the highest of `width` bits. */
export interface Font {
  width: number;
  height: number;
  glyphs: Map<number, number[]>;
}
