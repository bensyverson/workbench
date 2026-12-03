# kit/workbench: the composed record, and what happens to it in a run

[README.md](README.md) says what a workbench file writes and what the check refuses. This page says what the check keeps (`composedOf(<record>).composed`) and the rules a player of it follows. [kit/run](../run/README.md) runs the record; a host draws it.

## The record

```
{ name, clock, viewControls,
  parts:  [{ name, dialect, version?, record, controls? }],
  wires:  [{ from, to, fromMember?, toMember?, convert, rename, delay, overflow?, dropped, fill?, set?, delivery? }],
  frames: [{ from, to, line, given, edge }],
  show, layout? }
```

- **`clock`** is `display` or `none` ("The clock source").
- **`parts`** are in `.part` order. A wired page is a part too, listed first: `{ name: "page", dialect: "page", controls }`, which kit/run never steps. `version` is there when a host loaded the package.
- **`wires`** are the ones that planned. A member wire's `from` or `to` is `<part>.<side>.<port>.<member>`, with `fromMember` or `toMember`, `{ port, member }`: a member's name may hold dots, and kit/run reads the runtime's max under `port`.
- **`convert`** has one entry per tagged leaf, `{ field, kind, rate?, from, to, fromId, toId, scale, offset }`. `field` is the consumer's name for the leaf, after the rename (`[].at` for a list's items' `at`). `from` and `to` are the frames as messages print them (`<dialect>.<frame>`); `fromId` and `toId` are their ids in the frame graph (`<part>.<frame>`, or `s`), which `replan` reads. A point converts by scale and offset per axis, a vector (or a rate of one) by scale per axis with a zero offset, a quantity by one magnitude, a `point1` by one scale and one offset.
- **`dropped`** lists the producer's record fields the consumer does not take. **`fill`** (only when there is one) gives each field the producer lacks and the consumer's Event input declares a default for, with that default. **`set`** (only when there is one) is the wire constant. kit/run adds both to every record after the conversions, since they are already in the consumer's frame, and never computes a value.
- **A param wire's** `to` is `<part>.param.<param>`, with no conversions and no `delivery`.
- **`delivery`** is the consumer's, `"reliable"` or `{ keepLast: n }`, for an Event wire.
- **`frames`** holds each `.edge` that planned, in call order: `given` is the word (`"fit"` or `"stretch"`) or the edge as written, normalized per axis (an anchor always as the pair `{ from, to }` of per-axis words), and `edge` the `{ scale, offset }` computed for the records the workbench was built with.
- **`show`** is the part a bare part names (null otherwise) and **`layout`** the page tree (README.md, "The page tree").

## Wires in a run

- **A wire never computes.** A wire constant is literal data, and a param wire carries the output's value as it is.
- **A delayed Event wire** gives the consumer only records stamped before its instant: one pushed at an instant where the consumer also steps waits for its next step, and there is no delay of a stated length.
- **A param wire** applies between instants, only when the value changes, as a logged `param` input, so the part rebuilds when build-time code reads the param, and replay and `why` see it. It therefore orders nothing within an instant: a loop through a param wire and an ordinary wire is no S115. A param's `min` and `max` are not in a seam, so kit/run checks each value as it applies it (N008).
- **An overflow policy** (`overflow: "keepLast" | "keepFirst"`) lets a consumer step take at most its max, the newest or the first, and drop the rest, counted in `stats().overflow`. A policy on a page wire replaces the page's fold, so the last release may not arrive.

## The frame graph, and a rebuild

The graph holds each part's frames as `<part>.<frame>` (two parts' frames never unify by name), the kit's `s` once, each Dialect's own `edges(record)`, then the `.edge` calls in order. A second path between two frames must agree with the first (S253). A `"fit"`, `"stretch"` or anchored edge is computed from both frames' extents for the built records.

**A rebuild inside a run plans again.** When a rebuild changes a part's content key, kit/run plans each wire's conversions again with `replan` (the same graph, from the records in force), and a host plans a stack from the record in force (`stackPlan`). A plan that fails (S251, S253, S254, S256) fails the rebuild: the previous revision runs on and the build event carries the diagnostic. An Event record already queued keeps the conversion it got when it crossed. The build event names each edge that moved.

**An anchor** aligns the two extents as numbers: on each axis the first frame's box, scaled (its ends swapped when the scale is negative), has its `from` point on the second box's `to` point, and `offset` is added after. It does not check that the scale makes the units agree, and it reads the declared extent, never what a view paints. A pair can place an upper view outside the bottom view's box (a caption under a figure): `stackPlan` then gives fractions below 0 or above 1.

## The page

A Control's record seam, kind and `perFrame` come from the part's UI. The composed page entry has `controls: { <page name>: { kind, seam, records, perFrame, latency?, keyed?, part?, control?, decl } }` (`part` and `control` on a part's own Control only, a copy of a shared one included; the declaration as data, its functions left out). kit/run checks a page input against it and delivers it to every wire from that Control at the input's own stamp; a host builds its forms and key maps from it.

The page lists only the Controls some wire takes. A Control no written wire feeds is automatic: its part's own, named `<part>.<control>`, with a wire to its input listed after the written ones, in the order of the parts. A keyed Control (`each`), one with `to`, a `record` one and one a wire names as `page.out["<part>.<control>"]` are their part's own too, even when only one part declares them, so adding a second renames nothing. A shared entry, named `<control>`, is there only where written wires take `page.out.<control>`. `page.out.<control>` into a part with its own resolves to it, unless the own is only automatic and the wire goes into another input: that wire is the shared Control's. Of two Controls binding one key code, the first declared takes the key (S121, or S129 when the file has not said).

For the queue bound the page is a frame part that sends each Control's `perFrame` records a display frame (`pageRuntimeFor`). Past the consumer's max a state Control **folds** (the first max − 1 in order, then the latest) and a delta one (`triggers`) **carries over** to the next steps, none dropped.

## What a view may play

`viewControls` is `{ "<part>.view.<view>": { "<control>": "<page Control>" | null } }`, one entry per view each part's UI declares (placed or not), with every Control that UI declares:

| The Control | Its value |
|---|---|
| part-local (with `to`, no Event input) | `"<part>.<control>"`: it needs no wire |
| the part's own with an Event input (keyed, or its copy of a shared one) | `"<part>.<control>"` once a wire takes it from the page, else `null` |
| shared | `"<control>"` once a wire carries it to this part, else `null` |

A name the entry lacks is not the part's, and a host refuses it; `null` is declared and taken away by the workbench file (the input hidden, or fed by another wire), and a host drops what the view sends to it, with no error. A part whose own is automatic and that also shares the name into another input has its own here. A host looks a view's `wb-control` up with `reachOf(viewControls, part, view)` and derives nothing itself. A workbench whose packages have no UI has `{}`, never nothing.

## The clock source

| `clock` | The run | The parts |
|---|---|---|
| `display` (no `.clock` call) | a display's frames move T; headless, `runUntil` moves it | any clock: tick, frame or demand |
| `none` | nothing moves T but an input: one instant at 0, then one per input | every part steps on demand; a tick or frame part is S123, and N016 in kit/run for a record built without the runtimes |

S116, S118, S123 and S128 need the parts' runtimes. A package without one builds, and kit/run refuses what it cannot run. A part whose `clock(record)` cannot be read is S128, and kit/run's N006 for a record built without that runtime.

## Queue bounds

Queues live in workbench time, so their length depends only on rates and per-step maxes. Each reliable Event wire's bound is the producer's per-step max (its runtime's `events.out`) times the most producer steps one consumer step can see: for a tick consumer, `ceil(<consumer period> / <producer period>)` of a tick producer; for a frame consumer, a window of the catch-up cap (1/15 s in the check); a demand consumer is woken by the Event, so one producer step. A frame producer counts as stepping at most every 1/240 s, except into a frame consumer, which steps on the same frames. A demand producer counts at most once per instant. A bound above the consumer's `events.in` max is S116. `queueProblems` is also kit/run's, with the run's own cap.

## Printing

`formatDiagnostic(d, base?)` prints a diagnostic with a line per side, then its fix:

```
<file>:<line>: <code> <message>
  from: <part>.out.<output>  <seam>  (<package> <version>)
  to:   <part>.in.<input>    <seam>  (<package> <version>)
  fix: <what to write>
```

Both side lines are left out when the two name the same thing of one part.
