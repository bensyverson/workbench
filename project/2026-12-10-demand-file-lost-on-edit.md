# A `.demand` Program loses a picked file on an edit

> **2026-12-11: Ben ruled option 3, as a field marker, built on leaf `LOhQVB`** (spec: `[host.keep]` in [HOST.md](../bench/HOST.md); the description below is of the behavior before it). The word is `keep` (`keep <name>: <type> = <default>`; it collides with nothing in the grammar, and `keep` stays usable as a name). Design: whenever a rebuild from an edit runs `init` (any clock), each `keep` field whose name and type are unchanged takes its old value after `init`; a changed type or a new field keeps what `init` gave; a state kept whole (clocked, same type) is as before. A `keep` field may hold a `Blob` or `File`: in memory only, no store, no 64 KiB cap. A rewind, a reset and a first load are not edits. A replay of a log spanning an edit reproduces the run on every engine. `persist keep` is a checker error. The generated form stops naming a file the state no longer holds. Passed over, per the ruling: automatic keeping, a clock option and re-applying the log. Not covered: an edit that changes the views or Controls starts a new run, which keeps nothing.

> **2026-12-11, later (Ben, leaf `bp0D5e`): a list, set or map no longer resets whole.** It drops only the entries holding the removed name and keeps the rest; a single value or a deeper name still takes what `init` gave.

> **2026-12-11: "a state kept whole is as before" was corrected on leaf `iYELjh`.** A state kept whole (clocked, same type) no longer carries a name the edited Program stopped declaring: a field holding one takes what `init` gave, with an N027 note, as the `keep` fields do — the engines split on a name the Program no longer declares, and a replay diverged (tree and IR stopped with N004, LIR and C read 0).

> **2026-12-10: keeping the state (option 1) was ruled, built (`61b66f19`) and reverted the same day (Ben).** The estimate below counted tests and Lens Bench but missed the larger cost: the guide teaches demand Programs that compute in `init`, which then showed stale values. The recommendation (option 3, a Program says what survives) is the open design, on `LOhQVB`.

Reported by a reviewer, 2026-12-10 (leaf q93abB): on a Program (or a workbench part) whose clock is
`.demand`, a person picks a file, then edits the program's text. The file is gone from the state,
although the form still shows its name. Confirmed for a single Program and a workbench alike.

## What happens, and why

The cause is one line, and it is not an accident: `Fresh::keep_state_of`
(`crates/wb-run/src/run/epoch.rs`) returns `StateFate::Init` whenever either build's clock is
`.demand`, so a demand Program's edit always runs `init`, and a consumed event record — a picked
file — is not re-applied: `install` (`crates/wb-run/src/run/rebuild.rs`) carries only *waiting*
records and held values, params and `persist` fields across a rebuild. The re-init is the recorded
deviation of 2026-12-07 in [the delivery decisions](2026-11-23-delivery-decisions.md) (session 62,
`TLXWIk`), filed as "one deviation for Ben to confirm", and documented in
[wb-run's README](../crates/wb-run/README.md) ("A demand Program always runs `init` on an edit").
The decision and the deviation both stand; the reported behavior is theirs, at HEAD.

A probe, `q93abB`, measured the variants (2026-12-10, debug build, `cargo test`):

- demand + a File event input: the file's effect is gone from the state after the edit;
- tick + the same Program: the edit keeps it (state kept, type hash equal);
- demand + a *value* input: the value survives (carried by name; the run steps once at the stamp,
  leaf `zkfuhr`) — so the loss is specific to consumed **event** inputs;
- the form: `Live`'s `shown` map keeps the Control's last file name across a retext, so the form
  names a file the state no longer holds (the browser's own file input does the same on a page).

The loss is general, not file-specific: any consumed event input of a demand Program leaves the
state on an edit. The file picker is just the case where a person gave the input and can see it gone.

## Why this is not fixed in the leaf

Every fix changes behavior the repo has recorded on purpose, and the recorded un-park is a feature
the leaf was told not to build:

1. **Demand keeps its state** (the one line the decision names). Measured with the branch disabled:
   2 wb-run tests and 12 wb-core tests fail — every Grip-drag preview test (Lens Bench's `init`
   traces its rays, so a kept state draws nothing new), the camera workbench's "runs `init` on an
   edit", session commits and package-edit reruns. Moving Lens's trace into `step` does not repair
   it: a kept demand state makes no step at the edit's stamp (the README passes "a step at every
   rebuild on a demand clock" over), so the drag still would not redraw. This is the pending
   decision; only Ben can overturn it.
2. **Re-apply the logged inputs to the rebuilt demand build** — "its state is what `init` and its
   inputs made of the build", taken literally. That is option C of the 2026-12-07 ruling, passed
   over for cost, and a faithful version re-fires the program's effects on every edit (a step that
   emits or requests re-emits and re-requests), which no mechanism here suppresses.
3. **The choice explicit per language** — the deviation's own un-park ("if a demand Program ever
   accumulates what an edit must keep"; a picked file is exactly that). A language feature:
   Bench syntax, the checker, wb-run and the docs. A new feature, out of the leaf's scope.

The two red probes are filed as ignored tests:
`wb-run` `tests/it/host_file.rs::a_picked_file_survives_an_edit_on_a_demand_clock` (the cause,
isolated) and `wb-core` `tests/it/file_in.rs::a_picked_file_survives_an_edit_of_the_text` (the
person's story, both symptoms). Each fails when its `#[ignore]` comes off.

## Recommendation

Take option 3 to Ben: the trigger the README named has arrived, and only it satisfies both recorded
facts (a picked file survives; Lens Bench's edit-shows). Option 1 is one line plus a Lens Bench
redesign and 14 test updates, if Ben wants demand to mean "accumulates" everywhere. Whichever
lands, the form's stale name is a symptom, not a cause: it lies only while the state drops the
file.