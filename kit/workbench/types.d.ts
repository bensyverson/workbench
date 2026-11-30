// The composed record, which kit/run runs, and what a diagnostic of a workbench carries beside kit/define's.

import type { BuildDiagnostic, Delivery } from "../define/define.js";
import type { Box, Edge } from "../seam/frames.js";
import type { ClockSource } from "./clock.js";
import type { Given } from "./edges.js";
import type { PageControl } from "./page.js";
import type { ViewControls } from "./view-controls.js";

/**
 * One side of a wire, an edge or a part: the part, its Dialect and package version (when the host loaded it), the port
 * (`out.picked`) or frame and its seam type or dims.
 */
export type Side = { part: string, dialect: string, version?: string, port?: string, frame?: string, seam?: string, dims?: number, has?: string[] };

/** A diagnostic of a workbench file: kit/define's, an S one about a wire or an edge with its sides. */
export type WorkbenchDiagnostic = BuildDiagnostic & { from?: Side, to?: Side };

/** `from` and `to` are the frames as messages print them (<dialect>.<frame>); `fromId` and `toId` their ids in the frame graph (<part>.<frame>, or s). */
export type Conversion = { field: string, kind: "point" | "vector" | "quantity", rate?: true, from: string, to: string, fromId: string, toId: string, scale: number[], offset: number[] };

/** What a wire drops when its records outrun the consumer's max. */
export type Overflow = "keepLast" | "keepFirst";

/** A wire end that is a port family's member: the family's port and the member, which the end's text joins with a dot. */
export type Member = { port: string, member: string };

/** One `.edge` call that planned, in order: its two frames (`<part>.<frame>`), its line, the edge as written and the edge computed. */
export type Frame = { from: string, to: string, line: number, given: Given, edge: Edge };

/** A placed view. In a stack, every view but the bottom one also carries the frame ids its placement runs between. */
export type ViewLeaf = { kind: "view", part: string, view: string, element: string | null, module: string, label: string, frame: string | null, render?: string, panel?: string, fit?: "width", from?: string, to?: string, hits?: "marked" | "all" | "none" };

export type PlacedNode =
  | ViewLeaf
  | ToolLeaf
  | { kind: "generated", name: string }
  | { kind: "tabs", items: PlacedNode[] }
  | { kind: "split", direction: "row" | "column", fractions: number[], items: PlacedNode[] }
  | { kind: "stack", items: ViewLeaf[] };

/** A placed view of a tool (kit/define's defineTool): no part is behind it, so it is outside workbench time. */
export type ToolLeaf = { kind: "tool", tool: string, view: string, label: string, panel: string };

/** The composed record. */
export type Composed = {
  name: string,
  /** An example run alone (presetOf): its required value inputs have no wire, and a run gives each its seam type's zero. */
  alone?: true,
  clock: ClockSource,
  viewControls: ViewControls,
  /** `program`: the Program's own name, where the part is named otherwise (an example run alone whose name no part may have). */
  parts: Array<{ name: string, program?: string, dialect: string, version?: string, record: Record<string, any>, controls?: Record<string, PageControl> }>,
  wires: Array<{ from: string, to: string, convert: Conversion[], rename: Record<string, string>, delay: boolean, overflow?: Overflow, dropped: string[], fill?: Record<string, unknown>, set?: Record<string, unknown>, delivery?: Delivery, fromMember?: Member, toMember?: Member }>,
  frames: Frame[],
  show: string | null,
  layout?: PlacedNode,
};

export type { Box };
