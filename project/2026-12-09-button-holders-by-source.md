# 2026-12-09: A button's holders are sources (`[gesture.hold]`, leaf 1D6wCS)

**The bug (revA81, session 80, older than it).** `wb-ui`'s `Downs` counted the holders of a trigger place but not of a button: a
buttons record set its field to one holder and cleared it on an `off`. So when key J and gamepad button 0 both held one button
and the gamepad let go, `Downs::holds` said the button was not held, the run's head released it, and a branch or `release_at_head`
logged a release while J was still down.

**The ruling (main thread, session 80).** A button counts its holders as a trigger place does: it is released only when its last
holder lets go.

**Why a count of records would not do.** A trigger's record is an edge — one place, `on` or `off` — so counting records counts
holders. A buttons record is a *snapshot of every field* from one source: `KeyState::buttons`, `controls_hold`'s record and
`devices::gamepad_records` each spell every button, saying `on` for each the source holds. Counting records therefore counts one
source's holds many times over. Tried first (this leaf): the count made every keyboard chord wrong — key A down, then key S down,
whose record says `a: true` again, so `a` had two holders and key A's up was swallowed as "another holder remains". Five wb-core
tests went red (`ver80_probes` ×2, `live_hold` ×2, `hold80_head_releases`), all of them about a place two holders hold.

**What landed.** A place is held by *holders*, and a holder is one of two things
(`crates/wb-ui/src/hold_marks.rs`): a trigger's holder is the record that pressed it (a note on twice is two notes, as wb-core's
log takes them), and a button's holder is a `Source` — `Pointer`, `Key`, `Device` or `Other`, anything the page cannot name. A
button is on while any source's record says it is down, and off when the last one says up. The source travels with the record:
`Downs::observe(control, record, source)`, `Player::play_from(.., source)` (`play` is `Other`, `device` is `Device`), and the
page's paths name theirs (`live/key_play.rs` and the workbench form's keys are `Key`, the pointer paths `Pointer`).

Delivery follows the same count, as a trigger's already did: `observe` returns whether the record is the run's, and a buttons
record is the run's when one of its places goes on or off — a second holder, an up while another holder remains, and an up for a
button nobody holds tell the run nothing. That last differs from a trigger's rule (an up nobody holds passes there) on purpose: a
buttons record names every button, so its `off` fields are not releases the run has not heard of, and passing one would deliver a
record whose other fields another source holds — the bug again.

**What this does not fix.** The record the run receives is still one source's snapshot, not the union: a pads record that releases
`latch` while a key holds `tap` says `tap: false`, and the run's last record says `tap` is up though the key still holds it. The
page's `Downs` is right; the log and the `step` see the last record. Fixing that means the page merging the sources' state into
one record before it is sent (wb-core has all three states: `KeyState`, `controls_hold::Held`, the last `Pad`), which is a larger
change than this leaf and belongs with the log's own `Held`/branch machinery.

> **Corrected the same day (leaf PIw3IJ).** "The pointer paths `Pointer`" below meant one `Pointer` for every pointer path:
> two pointers holding one button through two view layers counted as one holder, and the first pointer's up logged a release
> while the other still held (revC81's probe `revc81_button_sources.rs`). `Source::Pointer` now carries the identity of the
> `Held` tracker that played the record: wb-core names each view layer's tracker by its first node id (unique among the live
> layers, stable for the layer's life — a range is reissued only when `show` releases every hold first), and gives the
> generated form's tracker (`FORM_POINTER`) and the single Program page's one tracker (`PAGE_POINTER`) a fixed id of their
> own. A button is released only when its last tracker lets go, as VIEWS.md `[gesture.hold]` says.
