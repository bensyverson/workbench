# wb-abi: the boundary between the core and the page

The output frame, defined once. The wasm answers every call with one frame of little-endian `u32` words and a blob of bytes: the DOM patches the call made, the visible window's text and highlight spans, diagnostics with UTF-16 ranges, requests to the host, an undo or redo step, and a panic message if the previous core died. Only flat values cross: no tree, no object. [wb-wasm](../wb-wasm/README.md) encodes frames; `web/abi.js` decodes them and is generated from this crate, so the two cannot disagree. No dependencies; builds for `wasm32-unknown-unknown`.

```rust,ignore
let mut bytes = Vec::new();
wb_abi::Frame { text_len: 3, ..Default::default() }.encode(&mut bytes);
let back = wb_abi::Frame::decode(&bytes)?;   // for tests and tools; the page uses web/abi.js
```

Regenerate the page's decoder after a change to `schema.rs`: `cargo run -p wb-abi --example gen_abi > web/abi.js`.

## API

| Item | Does |
|---|---|
| `schema` | every number the frame uses, as `u32` constants in groups (`header`, `flags`, `span_kind`, `severity`, `stride`, `request`, `mime`, `event`, `op`), each with an `ALL` table; `VERSION`, `PATCH_ARGS`, `ROOT_NODE` |
| `pack_code("W001")`, `unpack_code(word)` | a diagnostic's code as the frame's one word: the letter in the top byte, the number below, so `W001` and `A001` differ (`codeText` in `web/abi.js` reads it back) |
| `Frame`, `Patch`, `Request`, `Span16`, `Diag16`, `EditStep`, `Window` | a frame as data; ranges are UTF-16 units |
| `Frame::encode(&mut Vec<u8>)`, `Frame::decode(&[u8])` | the writer, and a reader that refuses another version, a short frame, a bad opcode or a blob range outside the blob |
| `text_hash(units)` | FNV-1a over UTF-16 units; every frame's `TEXT_HASH` word is the hash of the whole document, so the page can compare content, not only length (`hashUnits` in `web/abi.js` is the same function) |
| `RunJob`, `RunReport`, `RunDiag`, `RunOutcome` (`encode`, `decode`) | (`VERSION` 10: a report carries `views: Option<Vec<String>>`, the names of the views the Program declares, which are the page's panes; `None` is "did not look", `Some(empty)` "none") what crosses between the editor core and the run worker: the text to check and run (tagged), and the findings (byte ranges of that text) and outcome (values as canonical JSON) that answer it. The page forwards both as opaque bytes, so only Rust reads them; a `Request::Run { job, bytes }` frame carries the job, `Request::CancelRun` stops the run in flight (version 4) |
| `Patch::{CreateBefore, TextNode, Move, RemoveAttr, Prop, MarkBox, UnmarkBox}` | what a view's diff needs beyond the chrome's patches (version 5): an element or a text node placed before a sibling (a text node is a node of its own, so text and elements mix), a node moved before a sibling, an attribute removed, a property such as an input's `value` set (the page does not write `value` or `checked` into the control a person is in), and a box that pointer events report their point against and whose size is reported (`MarkBox`; `UnmarkBox`, version 6, takes it off, so a box the next tree does not mark stops reporting) |
| `MeasureJob`, `MeasureAnswer`, `Ask`, `MeasureDecodeError`, `schema::{measure_kind, measure_words}` | the page's text measuring (version 6): a job is strings with their face (a CSS `font` shorthand), an answer is their widths in CSS pixels, in order. `Request::Measure { job, bytes }` carries the job, at most one in a frame; the page reads it with `readMeasure` and answers with `encodeWidths` (`web/measure.js` does both), and the core takes the answer through its `measured` call (`wb_ui::measure::Measurer::answer`). Cached by face and text on the core's side |
| `Event`, `EventDecodeError`, `schema::{event, mods, event_words}` | what the page forwards from a view's node (`LISTEN`), as words the page writes (`encodeEvent` in `web/abi.js`, generated) and the core reads: node, target (the element hit), kind (`POINTER_DOWN`, `_MOVE`, `_UP`, `_CANCEL`, `INPUT`, `CHANGE_VALUE`, `RESIZE`, `ACTIVATE`), modifier bits, pointer id, the point in the marked box and the box's size (`f32`), the node ids painted under the pointer, top first (`under`, version 7: the page's `elementsFromPoint`, read by a record drag), and a control's value as text (version 8 adds `GAMEPAD`, `MIDI` and `GESTURE`, which carry no node: the device readings as JSON in the value, and the page's first gesture; and `Request::Devices`, which names the devices the page should listen to). The chrome's `CLICK` and `CHANGE` keep their three-number call |
| `schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN}` | a view's node ids come from a range of their own, above the chrome's |
| `Seen`, `SeenDecodeError`, `schema::seen_words` | the page's viewport at a pointer's release (`viewportOf`; a release off it cancels a drag, `[gesture.release]`, Ben 2026-12-07): one box, four `f32` words, from the marked box's top left (`encodeSeen` in `web/abi.js`, generated; `tests/it/seen.rs` and `web/test/dom-seen.test.mjs` hold the two encoders to one set of bytes in `web/test/fixtures/seen-bytes.hex`). It travels beside the release's `Event` (`live_event_seen`), not inside it, so the event layout and `VERSION` are unchanged, and `Seen` carries no version of its own: its layout changed 2026-12-07 from three boxes and a flags word to the one box, with `VERSION` kept at 9 then because the page and the core ship as one build |
| `request` kinds 8 to 20, `Request::{StorageGet, StorageSet, Mark, Keys, Frames, Step, Log, Slots, More, Open, GpuProgram, GpuDraw, GpuRead}` (version 9) | the page core's and the GPU's words. A request record is **seven words** now (`stride::REQUEST`; the sixth argument `f` is `Download`'s tag and `GpuDraw`'s uniform length). 8 `STORAGE_GET` (answered by the core's `stored`) and 9 `STORAGE_SET`; 10 `MARK`, 13 `STEP`, 14 `LOG`, 15 `SLOTS`, 17 `OPEN` (the run worker's, forwarded to the editor core); 11 `KEYS`; 12 `FRAMES`; 16 `MORE`; 18 `GPU_PROGRAM` (GLSL text, an encoded `GpuTable`, an id), 19 `GPU_DRAW` (program, node, size, uniform words), 20 `GPU_READ` (node, tag); 21 and up are audio's. `CANCEL_RUN` (5) stays until the session leaf retires it. `Download` gains `tag`. Events 14 `KEY_DOWN`, 15 `KEY_UP` (the value is the `KeyboardEvent.code`), 16 `BLUR`; `span_kind::MARK`; the groups `store_status`, `save_outcome`, `key_mods::ANY`, `gpu_type`, `gpu_answer`, `message_kind`; and `key_mark`, the first group of **strings** (`strings!` in `schema.rs`; the generator writes them as frozen objects of strings) |
| `LogTail`, `LogEntry`, `RunSlots`, `KeyTable`, `KeyEntry` (`relay.rs`), `GpuTable`, `GpuUniform`, `GpuAnswer`, `GpuOutcome` (`gpu.rs`), `RunFile` | the messages the page forwards without reading (the first three, and `RunJob` and `RunReport`, whose new fields are `step`, `base_step`, `moves`, `kind` (a `job_kind`), `files` and the recovery `log`, and `step` and `refusal`) or reads to act on (`KeyTable` by `readKeyTable`, `GpuTable` by `readGpuTable`, which also writes `GpuAnswer` with `encodeGpuAnswer`). All use `wire.rs`'s one writer and reader: `u32` words and length-prefixed UTF-8, the version first and a `message_kind` second; a count the rest of the bytes cannot hold is refused |
| `abi_js()` | the text of `web/abi.js`: the groups as frozen objects, `readFrame(buffer)` and `encodeEvent(event)` |

## Invariants

- **One definition.** Header words, opcodes and kinds exist once, in `schema.rs`; the JS file is generated from the same tables. `tests/it/frame.rs` fails when the committed `web/abi.js` differs from `abi_js()`.
- **Header indices are table positions** (`0..WORDS`); a new header word goes at the end and bumps `VERSION`.
- **Strings are UTF-8 in the blob** and named by offset and length; the window's and an edit's text are UTF-16 in their own sections, padded to a whole word.
- **Patches address nodes by id.** Id 0 is the page's root element; the core allocates the rest.
- **A frame's size follows what changed**, not the document: spans and text are only the requested window's.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p wb-abi --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

## Traps

- **A test that writes a message's bytes by hand fails after a `VERSION` bump** → build the first word from `schema::VERSION` (`tests/it/measure.rs` did). The hand-written fixtures under `web/test/fixtures/` (`key-table-bytes.hex`, `gpu-table-bytes.hex`, `gpu-answer-bytes.hex`, `gpu-failed-bytes.hex`) carry the version in their first word: edit it with the bump. (confirmed 2026-12-07)
- **`web_abi_js_is_the_generators_output` fails** → run the generator command above and commit the new `web/abi.js`. (confirmed 2026-12-04)
