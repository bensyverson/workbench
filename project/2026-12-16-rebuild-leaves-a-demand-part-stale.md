# A rebuild leaves a demand workbench's parts on the values their wires last carried

> **Fixed, 2026-12-16** (leaf `TzOSGr`): reproduced on the designed camera fixture (`cargo test -p wb-run --test it rebuild_crossing`, red before the change: the scene kept the old lens's blur), then fixed in `wb-run`. Not option (a) as written: no part is made due. A rebuilt part's changed outputs cross at the rebuild instant, stepped or not, and the record marks it (`rebuildCrossing`) so older records replay as they ran ([wb-run's README](../crates/wb-run/README.md)). The page runs a delayed wire's crossing after an edit too. The Lens Bench table below was not re-measured. Leaf `dKihew` is no longer blocked by this.

**Finding, 2026-12-16** (leaf `dKihew`, the lens-bench scene swap). A workbench text put in force rebuilds every
part on the new text, and the part whose text changed shows the edit. Its **consumers do not**: no instant is due
after a rebuild, so no part steps, so no wire crosses, and a part that reads another part's output keeps the value
it last saw — until the next input arrives. A run the page sends no frames for (`.clock(.none)`, the shape Lens
Bench has: a heavy lens that solves on input alone) has no next instant of its own, so the stale value stands.

## What was measured

Lens Bench, the headless page (`crates/wb-core`'s `it` binary, a scratch test over `LiveBench`, 2026-12-16):
retext `examples/lens-bench/lens-bench.bench` with `radius: 321.0` changed to `322.0`, then compare the page with
a fresh open of the same text.

| part | after the retext | a fresh open of the same text |
|---|---|---|
| `design` | `EFL 99.90 mm, BFL 65.27 mm` | the same |
| `stage` | `sharp 8.80 m to infinity` | `sharp 8.79 m to infinity` |

The design re-solved; the stage's state, its text and the picture it renders are the pre-edit lens's. Running
`live_bench::run_crossings` straight after the rebuild changes nothing: it answers `true` without stepping, because
`WorkbenchRun::step` finds no instant due. `rebuild_now_in` runs the run to the rebuild's own stamp, and nothing at
that stamp is due.

## Why no test caught it before

Lens Bench's stage was a stand-in scene whose only lens-derived drawing is the floor's focus line, at
`st.lens.focus` — the object distance, which a radius edit does not move. The `scene` package the gallery's two
cameras carry reads the lens's focal length, aperture and sensor in its picture, its top view, its Objects panel and
its text, so every one of them goes stale. The swap (leaf `dKihew`) is what exposed it;
`revc84_live_parts::a_page_after_edits_of_one_part_and_their_undo_shows_what_a_fresh_open_shows` is the test that
refuses it, on its "design literal" step.

## It is not the scene's clock

Putting the scene's `clock` hook back to `.frame` and dropping Lens Bench's `.clock(.none)` (display pacing, the
only way a `.frame` part is legal — `[wb.clock]` refuses `.clock(.none)` beside one, S123) does not fix it and
costs more: every step of the same test then differs, the page's 72,007 patches against a fresh open's 72,009, and
the run loses the instant at 0 that `[wb.instant-zero]` gives a run with no frames, so the stage opens on its own
default lens instead of the wire's.

## What would fix it

- **(a) In `wb-run`: a rebuild marks each part it built again as due for one instant**, so its outputs cross as
  they do after an input — the page's own rule since 1a402e14 ("Runs a delayed wire's crossing without waiting for
  the next input"), generalized from an input to a rebuild. It changes when parts step, so it wants its own leaf and
  the dual review a change to a run's time gets.
- **(b) Until then**, a workbench that wants its views to follow an edit of another part must be clocked
  (`.clock(.display)`, or a part whose clock is not `.demand`), which costs the instant at 0 and the run's
  frames.

Not landed: the scene swap (leaf `dKihew`) waits for (a), so Lens Bench keeps its stand-in scene and the test stays live. The swap is staged, uncommitted, in the worktree `.claude/worktrees/q-lens`.
