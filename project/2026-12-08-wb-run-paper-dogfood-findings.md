# `wb run` paper dogfood: findings

*2026-12-08, session 71. Leaf `7m2j5c`. Three blind legs (two Sonnet, one Haiku) wrote `wb run` scripts from a draft `--help` before anything was built, per AGENTS.md "Dogfood our own designs". Read as design research ([dogfooding.md](dogfooding.md)): a leg's guess is friction in our context, not a spec.*

## Setup

Each leg got a folder with `TASK.md`, the draft help `wb-run-help.txt` (written by the main thread from [the design](2026-12-08-wb-run-design.md) sections 1 to 5 and 10, with Ben's rulings), `guide/` as of `96182603`, and three workbenches: `examples/fm-synth`, `examples/lens-bench`, and arm A's `epidemic-sonnet` (`~/wb-trials/2026-12-08/epidemic-sonnet/work`). No `wb` binary, so no `names` output. Tasks: (a) a key of the FM synth's keyboard plays a note and release ends it; (b) a Grip drag in Lens Bench's section view changes what its panel shows; (c) the epidemic's infection rate moves its peak. Each script must fail when the thing is broken (a key on the wrong note, a silent synth, a Grip writing the wrong field, a slider that does nothing). The folders: `/private/tmp/claude-501/s/858672628607/scratchpad/paper71-{sonnet1,sonnet2,haiku}` (transient).

| Leg | Tokens (subagent total) | Tool calls | Wall | Difficulty a / b / c / overall |
|---|---|---|---|---|
| sonnet1 | 78,281 | 9 | 71 s | 4 / 4 / 2 / 3.5 |
| sonnet2 | 84,662 | 14 | 92 s | 4 / 4 / 2 / 3.5 |
| haiku | 102,569 | 14 | 111 s | 3 / 4 / 2 / 3 |

Figures from the Agent tool's completion notices. `wb` calls: none (paper). Input and output tokens apart are not reported by the subagent notice.

## What held

The verbs read without trouble: every leg wrote `control`, `hold`/`release`, `wait`, `expect`, `print` and `diagnostics` as the help meant. The failure model (an assertion goes on, a failed act cascades) was understood and used. Every leg called the epidemic task direct (2/5). Nobody wanted positional arguments or the URL form; G2 stands.

## Behaviors the legs wanted

1. **Prove which note sounded**, not only that something sounded (all three; haiku invented `expect audio=note 48`). Peak and RMS pass a key wired to the wrong note.
2. **Reach an element the author gave no key**: Lens Bench's Grip handles have no `key:` or label, so all three computed a point by hand from the sag formula, the most brittle line in any script.
3. **Assert a change or a range**, not only an exact value: "changed since before", above or below, a tolerance for floats, a negative check (all three). With exact equality only, every leg re-implemented the epidemic in Python or JavaScript to get a number.
4. **Assert on what a view or panel shows**, not only a part's `text` hook (all three; the readouts panel and the prescription are views).
5. **Assert what an edit wrote**: that a Grip wrote `radius` of surface 1, above 83.6 (all three).
6. **Know the names without the source**: a Program's part name (`fm`? `epiano`? `outbreak`?), its panes, Controls and outputs. Every address was a guess. Some of this is the paper setup (`names` prints at open), but the help never says the scheme for a Program file, only for a workbench file.
7. **Know which of three verbs changes a number**: `control`, `set param=` and `set path=` all seemed to fit the epidemic's `to:` slider.
8. **Semantics the help left open**: which window `expect audio=` reads; whether `hold` without `for=` stays down across the next lines; whether `drag` ends with the pointer up and commits then; which Program opens at start; what `control`'s `press=`, `index=`, `hold=` mean; whether a failed `expect` exits 1.

## Options, then a recommendation, per behavior

**1, pitch.** (a) `audio` reports the strongest partial in Hz and the nearest note name; `expect audio=pitch value=<Hz> within=<cents>`. (b) The view's pressed key in `print`, asserted with a pane `has=`. (c) Each voice's note as an output the synth declares. (d) A spectrum dump. (e) Docs only: tell authors to expose the note in the `text` hook. **Recommend (a)**: generic to any audio workbench, needs no author work, and an estimate (autocorrelation over the window since the last `audio`) is small. (b) comes free with behavior 4.

**2, keyless elements.** (a) `names` lists every element that takes a gesture, keyed or not; an unkeyed one gets a positional segment (`el=crossSection/2/1`) and its landed point and label. (b) Address a Grip by the literal it edits (`grip=design.surface.0.radius`). (c) A checker warning on a gesture element with no key. (d) The nth gesture element of a view (`el=crossSection/grip:3`). (e) `drag ... by=<dx>,<dy>`, relative to the element's own point. **Recommend (a) with (b) and (e)**: (a) means `names` always gives a copyable address; (b) is the stable, meaningful address for a Grip (what a person thinks they are dragging) and it survives a layout change; (e) removes the hand-computed destination. (c) is a later lint if keys stay rare.

**3 to 5, assertions.** (a) Comparators on `expect`: `value=` with `within=`, `above=`, `below=`, `has=`, `lacks=`. (b) `changed=yes|no` against the same subject's value at the previous `expect` or `print` of it. (c) Variables (`let before = ...`). (d) A subject per thing a person checks: `out=`, `text=` (a part's hook), `pane=` (a view's outline or a panel's boxes, as `print` shows it), `path=` (a literal read back from the source, the mirror of `set path=`), `audio=`, `diag=`. (e) A snapshot file compared on rerun. **Recommend (a), (b) and (d)**; (c) is more language than a script needs, and (e) is `record` and `wb play --replay`'s job.

**6 and 7, names and verbs.** Docs and errors, no new mechanism: the help shows a sample `names` block for a Program and for a workbench, says a Program file's part is its open `pub let` and its panes are its view names, and says plainly: **`control` plays a Control through the form; `set` writes a literal by name or path** (a Control with `to:` is reached either way, and `control` is the person's way). `set param=` on a Control name, or `control` on a param, is an error whose tip names the other verb.

**8, semantics.** Docs: `expect audio=` reads the window since the last `audio` or audio `expect`; `hold` without `for=` stays down until `release`; `drag` ends with the pointer up, and a Grip commits then (its `edit` row prints); the first `pub let` opens, as the page does; a failed `expect` exits 1.

## What changes

The design takes these as a marked correction (its "Ben's rulings" section is above it): the `expect` subjects and comparators, `changed=`, `audio` pitch, `names` listing every gesture element with positional segments for unkeyed nodes, `grip=` addressing and `drag by=`, the help's naming and verb text, and the semantics in 8. No grammar change. These widen the gestures leaf (`Qbg9Gf`), the audio leaf (`uIN1DL`) and the command table (`7EjKJR`); nothing new needs Ben (none is a taste call: each follows from the task's own bar, "fails when broken").

The live dogfood (`8m9cs5`) reruns the same three tasks on the built `wb run` with planted defects; these legs' scripts are its baseline.
