//! The frame's numbers, defined once. Each group is a module of `u32` constants and an `ALL`
//! table of `(name, value)`; `js.rs` writes the same tables into `web/abi.js`, so the page
//! cannot disagree with the core.

macro_rules! table {
    ($(#[$doc:meta])* $group:ident { $($(#[$d:meta])* $name:ident = $val:expr),* $(,)? }) => {
        $(#[$doc])*
        pub mod $group {
            $($(#[$d])* pub const $name: u32 = $val;)*
            /// Every `(name, value)` of the group, for the JS generator and for tests.
            pub const ALL: &[(&str, u32)] = &[$((stringify!($name), $val)),*];
        }
    };
}

/// Bumped when the layout changes; the page refuses a frame of another version.
pub const VERSION: u32 = 18;

table! {
    /// Word indices of the fixed header. Every field is one little-endian `u32`.
    header {
        VERSION = 0,
        FLAGS = 1,
        /// The document's length in UTF-16 units.
        TEXT_LEN = 2,
        NLINES = 3,
        /// The line window the frame carries text and spans for (`WIN_HI` exclusive).
        WIN_LO = 4,
        WIN_HI = 5,
        N_SPANS = 6,
        N_DIAGS = 7,
        PATCH_WORDS = 8,
        N_REQUESTS = 9,
        BLOB_BYTES = 10,
        /// An undo or redo step the editor must apply: a range, then the replacement.
        EDIT_START = 11,
        EDIT_DEL = 12,
        /// The replacement's length in UTF-16 units.
        EDIT_INS = 13,
        CARET = 14,
        UNDO_DEPTH = 15,
        REDO_DEPTH = 16,
        /// The window's text in UTF-16 units.
        WIN_TEXT = 17,
        /// The panic message that stopped the previous core, as a blob offset and length (0, 0 when none).
        PANIC_OFF = 18,
        PANIC_LEN = 19,
        /// A hash of the document's UTF-16 units (`frame::text_hash`), so the page can compare content, not only length.
        TEXT_HASH = 20,
        /// The timeline's move count the frame's commits were described against (the page hands it back to the editor core's `commit`); 0 on any other frame.
        COMMIT_MOVES = 21,
        /// A live frame's commits (`commit::encode_commits`), as a blob offset and length (0, 0 when none): the page passes the bytes to the editor core's `commit` untouched.
        COMMITS_OFF = 22,
        COMMITS_LEN = 23,
        /// Wrapping words; one more than the last field.
        WORDS = 24,
    }
}

table! {
    /// Bits of the header's `FLAGS`.
    flags {
        /// The spans describe older text: the edit was not reparsed yet.
        STALE = 1,
        /// The frame carries an undo or redo step to apply.
        HAS_EDIT = 2,
        COMPOSING = 4,
    }
}

table! {
    /// The `NO_CARET` value of `CARET`: no selection change.
    sentinel {
        NO_CARET = 0xffff_ffff,
    }
}

table! {
    /// Highlight classes of a span. Classes of the source language's lexical shapes.
    span_kind {
        KEYWORD = 1,
        NUMBER = 2,
        STRING = 3,
        CHAR = 4,
        COMMENT = 5,
        TYPE_NAME = 6,
        FN_NAME = 7,
        DOC_COMMENT = 8,
        /// The source range a run's step named (version 9): the editor core paints it as the current mark.
        MARK = 9,
    }
}

table! {
    /// A diagnostic's severity word.
    severity {
        ERROR = 0,
        WARNING = 1,
        /// Information, not a defect (a layout finding): shown, never a problem.
        NOTE = 2,
    }
}

table! {
    /// Words per record in each section.
    stride {
        SPAN = 3,
        DIAG = 6,
        /// A request record is its kind and six arguments, `a` to `f` (version 9: `f` is new).
        REQUEST = 7,
    }
}

table! {
    /// Request kinds. A request asks the host for something the core cannot do itself.
    request {
        /// Call `tick` after `a` milliseconds.
        TIMER = 1,
        /// Offer a file: `a`/`b` the name (blob offset, length), `c`/`d` the bytes, `e` a mime kind.
        DOWNLOAD = 2,
        /// Call `bundle` with the wasm bytes the page holds.
        NEED_WASM = 3,
        /// Hand the bytes (`a` offset, `b` length in the blob) to the run worker as its job, tagged `c`, made when the core had heard of `d` run workers thrown away (one made for a worker since gone is dropped and told to `run_dropped`); its report goes to `apply_report`, or `run_failed(c, message)` if the worker died.
        RUN = 4,
        // 5 was `CANCEL_RUN`, retired by the session leaf (uE2G9V) with no version bump: the core stopped sending it,
        // and an edit no longer stops the run worker. The number stays unused.
        /// Measure strings in the page: `a`/`b` the encoded `MeasureJob` (blob offset, length), `c` its tag. The page answers with `MeasureAnswer` bytes through the core's `measured` call (version 6). At most one in a frame.
        MEASURE = 6,
        /// Listen to the devices a Control takes (`web/devices.js`) and forward what they report as `GAMEPAD` and `MIDI` events: `a` is 1 for a gamepad, `b` is 1 for MIDI (version 8). The page asks for MIDI only on this.
        DEVICES = 7,
        /// Read a key from the page's storage: `a`/`b` the key (blob offset, length), `f` a tag the answer names. The page answers with the core's `stored(tag, status, bytes)` (version 9).
        STORAGE_GET = 8,
        /// Write a key to the page's storage: `a`/`b` the key, `c`/`d` the bytes. No answer; a refusal is remembered for the visit.
        STORAGE_SET = 9,
        /// A run's step named a source range: `a`/`b` the file name, `c` start, `d` end (UTF-16 units), `e` a hash of the text they are against. The page forwards it from the run worker to the editor core's `mark`.
        MARK = 10,
        /// This instance's key table changed: `a`/`b` an encoded `KeyTable`. The page keeps one table per instance.
        KEYS = 11,
        /// Start (`a` = 1) or stop (`a` = 0) the frame loop.
        FRAMES = 12,
        /// The run moved to a history step: `a` the step id, `b` the timeline's move count. Forwarded to the editor core's `at_step`.
        STEP = 13,
        /// The run logged inputs: `a`/`b` an encoded `LogTail`. Forwarded to the editor core's `log_tail`.
        LOG = 14,
        /// The run's findings slots: `a`/`b` an encoded `RunSlots`. Forwarded to the editor core's `run_slots`.
        SLOTS = 15,
        /// A call left work: the page calls `live_continue` in a later task, inside the run worker.
        MORE = 16,
        /// Open a file of a package: `a`/`b` its label, `c`/`d` its path, `e` the package's number in the open workbench (1 for the first; two packages may share a label). Forwarded to the editor core's `open_file`.
        OPEN = 17,
        /// Keep a GPU program (version 9): `a`/`b` the GLSL text, `c`/`d` an encoded `GpuTable`, `e` the program's id.
        GPU_PROGRAM = 18,
        /// Draw a program to a canvas node: `a` the program id, `b` the node, `c` and `d` the size in pixels, `e`/`f` the uniform words (blob offset, length in bytes; their layout is the table's).
        GPU_DRAW = 19,
        /// Read the last draw to node `a` back as `RGBA32F`: `b` a tag the `GpuAnswer` names. The page answers through the core's `live_gpu_answered`.
        GPU_READ = 20,
        /// The live views wait for the page's first gesture (`a` = 1) or no longer do (`a` = 0), because a Control takes keys or a device (version 11). The page covers the views while locked.
        LOCKED = 21,
        /// A report the run worker owes the editor core, made after its answer (the job it kept waiting through a recovery's replay): `a`/`b` an encoded `RunReport`. Forwarded to the editor core's `report`, then the page asks for the views of a new run as it does after any report. No `VERSION` bump: additive.
        REPORT = 22,
        /// What the run plays (version 14): `a` the rate in samples a second, `b` the channels (1 or 2), `c` the samples in a block; all 0 when the run has no sound. The page opens its audio output at the rate (or closes it), on its first gesture.
        AUDIO_FORMAT = 23,
        /// Blocks the run made for the device (version 14): `a` the channels, `b` the samples in a block, `c`/`d` the f32 samples (blob offset, length in bytes), little-endian, block after block, each block's channels one after the other. The page hands them to its audio worklet.
        AUDIO_BLOCKS = 24,
        /// Ask Claude with the page's one tool: `a`/`b` the prompt, `c`/`d` the tool as JSON (`name`, `description`, `inputSchema`), `e` the request's id. The page calls `claude.use("sample")` and answers through the editor core's `agent_text`, `agent_tool`, `agent_done` and `agent_failed`, each carrying the id. No `VERSION` bump: additive.
        SAMPLE = 25,
        /// Abort the `sample` call of request `a`. No `VERSION` bump: additive.
        SAMPLE_ABORT = 26,
        /// Print a finding to the browser console as one line (additive, no `VERSION` bump): `a`/`b` the line (blob offset, length), `c` its `severity`. The page reads none of the line.
        CONSOLE = 27,
        /// A book link's command for the run worker (additive, no `VERSION` bump): `a`/`b` the command as a `wb:` URL (blob offset, length). The page hands it to the run worker's `live_book`; the editor core has already resolved and checked it.
        BOOK = 28,
        /// Why the run worker could not do a book link's command (additive, no `VERSION` bump): `a`/`b` the message (blob offset, length). The page hands it to the editor core's `book_refused`, which says it in the Book pane.
        BOOK_REFUSED = 29,
        /// Say a short message over the page (additive, no `VERSION` bump): `a`/`b` the text (blob offset, length). A
        /// file refused on an element of a view (`[host.file-control]`) is said this way.
        SAY = 30,
        /// A step asked for a picture to be decoded (additive, no `VERSION` bump): `a`/`b` the file's bytes (blob offset, length), `c` the longest side wanted (0 keeps the size), `f` a tag. The page answers through the run worker's `live_pictured`.
        DECODE = 31,
        /// A step asked for a picture to be encoded (additive, no `VERSION` bump): `a`/`b` its RGBA bytes (blob offset, length), `c` the width, `d` the height, `e` the `picture_format` and, 8 bits up, the quality (1 to 100), `f` a tag. Answered as `DECODE`.
        ENCODE = 32,
        /// A run's Program keeps `persist` values and the run worker has not read the store (additive, no `VERSION` bump).
        /// The page reads what it keeps and answers the run worker's `live_kept`.
        KEPT_LOAD = 40,
        /// Keep a Program's store (additive): `a`/`b` the Program's name, `c`/`d` the JSON object to keep in its place.
        KEPT_SAVE = 41,
        /// The kept values are not read or written, and why (additive): `a`/`b` the message, for the person.
        KEPT_REFUSED = 42,
        /// A request for the side that performs it (additive, no `VERSION` bump): `a`/`b` an encoded `LogTail`: what is handed over, behind what the run has to say first, `c`/`d` what the performer is given, as JSON (UTF-8): the call of an `Ask` (of `sample`), of a tool or of a `Fetch`, `e` the `performer`, `f` the run's tag for it. A page that performs has the editor core's `handed` remember the bytes BEFORE it performs, and performs only what that call accepted; the answer goes to the run worker's `live_performed` (an ask or a tool call) or `live_fetched` (a fetch) with the tag.
        PERFORM = 43,
        /// A call of a tool waits for what its server lists (additive, no `VERSION` bump): `a`/`b` the server's name, `f` the listing's tag. The page answers the run worker's `live_listed` with what it was told, and always answers.
        LIST_TOOLS = 44,
        /// A fetch of an endpoint with an `auth` waits for a key (additive, no `VERSION` bump): `a`/`b` the file's name, `c`/`d` the endpoint's origin and the secret's name with a space between them (neither holds one), `f` the question's tag. The page answers the run worker's `live_keyed` with whether it holds a value, never the value, and asks the person where it holds none.
        ASK_KEY = 45,
        /// A person opened a file in the editor core (additive, no `VERSION` bump): `a`/`b` its name. The page drops every key it holds under that name, as what was typed for an earlier file of it is not this one's.
        FORGET_KEYS = 46,
    }
}

table! {
    /// The length of a secret's value, in bytes: the one rule `wb`'s settings and the page's dialog hold a key to
    /// (bench/HOST.md `[host.secret]`).
    key_value {
        MIN = 8,
        MAX = 8192,
    }
}

table! {
    /// Whom a `PERFORM` request is for.
    performer {
        FETCH = 0,
        ASK = 1,
        TOOL = 2,
    }
}

table! {
    /// What a download's bytes are, for its `Blob`'s type.
    mime {
        HTML = 0,
        TEXT = 1,
        /// Any other bytes (`application/octet-stream`).
        BINARY = 2,
        /// A zip archive (`application/zip`).
        ZIP = 3,
    }
}

table! {
    /// Event kinds the page forwards, by node id. `CLICK` and `CHANGE` are the chrome's scalar calls
    /// (`event(node, kind, value)`); every other kind is a view's and crosses as an encoded
    /// [`crate::Event`] (`event_words`), carrying its target, its modifiers and, as the kind needs, the
    /// point in a marked box and that box's size, or the element's value as text.
    event {
        CLICK = 1,
        /// `value` is the chosen option's index.
        CHANGE = 2,
        /// A pointer went down on the node or inside it. `x`, `y`, `box_w`, `box_h` are in CSS pixels,
        /// the point from the top left of the nearest box marked by `op::MARK_BOX` at or above the node
        /// (the node's own box when none is), the size that box's.
        POINTER_DOWN = 3,
        POINTER_MOVE = 4,
        POINTER_UP = 5,
        /// The browser lost the pointer.
        POINTER_CANCEL = 6,
        /// A native control's value changed (every step of a drag or a keystroke): `value` is its text
        /// (a checkbox or radio: `true` or `false`).
        INPUT = 7,
        /// A native control's value was left: `value` as for `INPUT`.
        CHANGE_VALUE = 8,
        /// A marked box's size changed, and once when it is first measured: `box_w`, `box_h`.
        RESIZE = 9,
        /// A click, with its target and modifiers (the chrome's `CLICK` has neither).
        ACTIVATE = 10,
        /// A gamepad read by the page, raw (`web/devices.js`): `value` is the JSON `{"t": ms, "buttons": [bool], "axes": [number]}`. Carries no node.
        GAMEPAD = 11,
        /// A MIDI message, raw: `value` is the JSON `{"t": ms, "bytes": [number]}`. Carries no node.
        MIDI = 12,
        /// The page's first user gesture (a device plays nothing before it): carries no node.
        GESTURE = 13,
        /// A key went down outside the controls that keep their own keys and matched a table: `value` is the `KeyboardEvent.code`; `node` is the focused node the core made (the run's, only when it goes to the run), or 0 (version 9); `pointer` names the table entry that matched, one more than its index in the instance's `KeyTable` (version 11: the code alone cannot say, since the page matches by the layout's letter first).
        KEY_DOWN = 14,
        KEY_UP = 15,
        /// The window lost the focus: carries no node.
        BLUR = 16,
    }
}

table! {
    /// What a storage read found, as the core's `stored(tag, status, bytes)` takes it.
    store_status {
        FOUND = 1,
        MISSING = 2,
        /// The browser refused the access, the read or the write; it stays refused for the visit.
        REFUSED = 3,
    }
}

table! {
    /// How a download came out, as the core's `saved(tag, outcome, code)` takes it.
    save_outcome {
        /// The host's own save took it.
        SAVED = 1,
        /// The browser's plain download took it.
        DOWNLOADED = 2,
        /// The host declined it or failed; `code` is its reason as text.
        REFUSED = 3,
    }
}

table! {
    /// The file formats an `ENCODE` request names, in the `host` package's order.
    picture_format {
        PNG = 0,
        JPEG = 1,
    }
}

table! {
    /// How a picture request came out, as the core's `live_pictured(tag, outcome, width, height, data)` takes it.
    picture_outcome {
        /// `data` is the pixels (a decode) or the file's bytes (an encode).
        DONE = 1,
        /// Past the browser's limit, or the kit's.
        TOO_LARGE = 2,
        /// `data` is why, as UTF-8 text.
        FAILED = 3,
    }
}

table! {
    /// Modifier masks of a key table's entries, beside `mods`' bits.
    key_mods {
        /// The entry matches whatever modifiers are held.
        ANY = 0xffff_ffff,
    }
}

table! {
    /// Which message a forwarded blob is: the second word of every message `wire.rs` writes.
    message_kind {
        JOB = 1,
        REPORT = 2,
        LOG = 3,
        SLOTS = 4,
        KEYS = 5,
        GPU_TABLE = 6,
        GPU_ANSWER = 7,
    }
}

table! {
    /// What a `RunJob` is for.
    job_kind {
        /// The editor's text at a settle.
        TEXT = 0,
        /// A file opened by name (an example).
        OPEN = 1,
        /// A replay of the log after the run worker was lost.
        RECOVER = 2,
        /// A text settled while a recovery was out: the log to replay, and the text the run takes in place when the replay ends (or, on a run already recovered, a text like any other).
        RECOVER_THEN_TEXT = 3,
        /// A text whose run was lost and is not recovered, the recovery having failed or the editor core restarted: a worker with no run holds a Program that fetches for the person before it starts one; in every other way it is a `TEXT`.
        TEXT_AFTER_LOSS = 4,
    }
}

table! {
    /// Why a `RunReport` answers no run.
    refusal {
        NONE = 0,
        /// The job's `base_step` or `moves` was not the run's current one.
        STALE_TIMELINE = 1,
        /// The job waits for a recovery's replay to end or for the store to be read: it is still out, and its report
        /// comes later (`request::REPORT`).
        DEFERRED = 2,
    }
}

table! {
    /// The scalar types of a GPU uniform; the draw's words are these types' bits.
    gpu_type {
        F32 = 1,
        I32 = 2,
        U32 = 3,
    }
}

table! {
    /// The formats of a GPU texture row ([`crate::GpuTexture`]). Only RGBA8 is made today;
    /// the float and unsigned-integer formats are reserved for data captures and are not sent yet.
    /// Not in `js.rs`' groups: the page reads no texture row until its half of textures lands.
    gpu_texture_format {
        RGBA8 = 1,
        RGBA32F = 2,
        RGBA32UI = 3,
    }
}

table! {
    /// What a `GpuAnswer` says.
    gpu_answer {
        /// The pixels of a read (`RGBA32F`), under the read's tag.
        PIXELS = 1,
        /// A program did not compile or link: the log, under the program's id.
        COMPILE_FAILED = 2,
        /// A read could not be made (no float color buffer, no such draw): the reason, under the read's tag.
        READ_FAILED = 3,
    }
}

/// Constants that are text, not numbers: each group is a module of `&str` constants and an `ALL`
/// table, written into `web/abi.js` as frozen objects of strings.
macro_rules! strings {
    ($(#[$doc:meta])* $group:ident { $($(#[$d:meta])* $name:ident = $val:expr),* $(,)? }) => {
        $(#[$doc])*
        pub mod $group {
            $($(#[$d])* pub const $name: &str = $val;)*
            /// Every `(name, value)` of the group, for the JS generator and for tests.
            pub const ALL: &[(&str, &str)] = &[$((stringify!($name), $val)),*];
        }
    };
}

strings! {
    /// The attribute that says a node's keys are its own, and its two values. Set by an ordinary `ATTR` patch; the page reads it when a key goes down.
    key_mark {
        ATTR = "data-wb-keys",
        /// Every key pressed inside the node is its own.
        OWN = "own",
        /// The keys a slider takes (the arrows, Home, End, Page Up and Down) are its own.
        SLIDER = "slider",
    }
}

strings! {
    /// The attribute that makes Return in a text box submit it (Shift+Return stays a line break), and its value. The page sends the
    /// box's value as an `ACTIVATE` on the node.
    enter_mark {
        ATTR = "data-wb-enter",
        SUBMIT = "submit",
    }
}

strings! {
    /// The names an accumulating surface's programs share with the page (`bench_gpu::role`): the texture row of the sum so
    /// far (`GpuTable`'s accumulator row), the pass index (an `int`) and the number of passes the sum holds (a `float`).
    /// The page sets the last two itself, so neither is in a table's words.
    gpu_name {
        ACCUMULATOR = "wb_acc",
        PASS = "wb_pass",
        PASSES = "wb_passes",
    }
}

strings! {
    /// The attribute whose change empties a text box, even one a person is in (the core changes its value each time the box's
    /// words were taken, as the box's own `value` is not written under a person's typing). Its first value empties nothing.
    clear_mark {
        ATTR = "data-wb-clear",
    }
}

strings! {
    /// The dialog that holds a write until the person answers (bench/HOST.md `[host.approval]`), drawn by the core in
    /// its own host, of class `HOST`. The page places it over everything and reports facts; the core decides.
    held_mark {
        HOST = "wb-held",
        /// On the dialog: the number of the write it shows. The page shows the dialog modal, puts the focus on it,
        /// and reports `CHANGE_VALUE` on it with `"<number> <time>"` once it has been painted.
        SHOWN = "data-wb-shown",
        /// On a button: its `ACTIVATE` carries the event's time, on the same clock.
        TIMED = "data-wb-timed",
        /// On the button Escape presses.
        ESCAPE = "data-wb-escape",
        /// On the box that scrolls, which the page measures.
        BOX = "data-wb-box",
        /// On the words that say there is more below. The page sets `BELOW` on them, empty, while the box holds more
        /// than it shows and its end has not been in view.
        MORE = "data-wb-more",
        BELOW = "data-wb-below",
    }
}

strings! {
    /// A Grip handle's marks. `ATTR` names the axis the handle moves along (the page's stylesheet picks its cursor from it, and
    /// the page coalesces its pointer moves); the page sets `HELD` on the handle, empty, from the press to the release.
    grip_mark {
        ATTR = "wb-grip",
        /// The handle moves along x, or nearer x than y.
        HORIZONTAL = "horizontal",
        /// The handle moves along y, or nearer y than x.
        VERTICAL = "vertical",
        /// The handle moves both ways (a translate, a rotation, a scale), or has no direction.
        FREE = "free",
        HELD = "wb-grip-held",
    }
}

strings! {
    /// A held element's marks (`hold(<input>, <index>)`, VIEWS.md `[gesture.hold]`). The kit sets `ATTR`, empty, on each element
    /// that is a hold (the page keeps the pointer there from the press, and lets go on Escape), and `HELD`, empty, on each whose
    /// place is down, whoever holds it; the paper styles `HELD`.
    hold_mark {
        ATTR = "data-hold",
        HELD = "data-held",
    }
}

strings! {
    /// The mark on an element that takes a pointer gesture (a `send`, `set`, `hold` or `grip` `on:`, or a `drag:`): the kit
    /// sets `ATTR`, empty, on each such element, and the page's stylesheet lets marked elements through a `hits: .marked`
    /// stack layer (`[wb.stack]`), which is exactly the set the core's hit test presses there.
    gesture_mark {
        ATTR = "wb-gesture",
    }
}

strings! {
    /// The attribute that asks the page to scroll a node into view when it is set or its value changes (the Book pane's heading
    /// that a `wb:book?...&at=<anchor>` link names; the value is a counter, so the same heading can be asked again).
    reveal_mark {
        ATTR = "data-wb-reveal",
    }
}

strings! {
    /// The attribute that keeps a scrolling box at its end as its content grows, unless the person scrolled up, and its value.
    scroll_mark {
        ATTR = "data-wb-scroll",
        END = "end",
    }
}

table! {
    /// Modifier keys held during an event, as bits of `Event::mods`.
    mods {
        SHIFT = 1,
        /// Alt, or Option.
        ALT = 2,
        CTRL = 4,
        /// Command, or the Windows key.
        META = 8,
    }
}

table! {
    /// Word indices of an encoded `Event` (little-endian `u32`s; the floats are `f32` bits), then the
    /// value's `VALUE_LEN` UTF-8 bytes padded to a whole word.
    event_words {
        NODE = 0,
        /// The element that was hit: `NODE` or one inside it.
        TARGET = 1,
        KIND = 2,
        MODS = 3,
        POINTER = 4,
        X = 5,
        Y = 6,
        BOX_W = 7,
        BOX_H = 8,
        VALUE_LEN = 9,
        /// How many node ids follow the head, one word each, before the value's bytes: the elements
        /// of the page the core made, painted under the pointer, top first (a pointer event's; 0 for the rest).
        UNDER_LEN = 10,
        /// Words before the ids.
        WORDS = 11,
    }
}

table! {
    /// What a measure message is: a job (the strings to measure) or its answer (the widths).
    measure_kind {
        ASK = 1,
        ANSWER = 2,
    }
}

table! {
    /// Word indices of a `Seen` (little-endian words): the page's viewport at a pointer's release, one box as `f32` left,
    /// top, right, bottom in CSS pixels from the marked box's top left. Not versioned by `VERSION`: it travels beside
    /// the event, never alone.
    seen_words {
        /// The document's visible area (the artifact's frame when embedded).
        VIEWPORT = 0,
        WORDS = 4,
    }
}

table! {
    /// Word indices of the head of a `MeasureJob` or `MeasureAnswer` (little-endian `u32`s); the job's two lengths for each ask, or the answer's `f32` widths, follow.
    measure_words {
        VERSION = 0,
        KIND = 1,
        /// The core's tag for the job; the answer names it again.
        JOB = 2,
        /// How many asks, or widths.
        COUNT = 3,
        WORDS = 4,
    }
}

table! {
    /// Patch opcodes. `PATCH_ARGS` gives each one's argument count (words after the opcode).
    op {
        /// `id, parent, ns, tagOff, tagLen`: a new element as the parent's last child. `ns` is 0 for HTML, 1 for SVG.
        CREATE = 1,
        /// `id, nameOff, nameLen, valOff, valLen`
        ATTR = 2,
        /// `id, off, len`: the node's text content.
        TEXT = 3,
        /// `id`: removes every child.
        CLEAR = 4,
        /// `id`: removes the node and its children.
        REMOVE = 5,
        /// `id, eventKind`: forward this kind of event with the node's id.
        LISTEN = 6,
        /// `id, parent`: a text editor widget as the parent's last child (the page draws it; the core owns its text).
        EDITOR = 7,
        /// `id, parent, before, ns, tagOff, tagLen`: a new element placed before the parent's child `before` (0: as the last child).
        CREATE_BEFORE = 8,
        /// `id, parent, before, off, len`: a new text node (a node of its own, so text and elements mix), placed as `CREATE_BEFORE` does.
        TEXT_NODE = 9,
        /// `id, parent, before`: an existing node moved before the parent's child `before` (0: to the end).
        MOVE = 10,
        /// `id, nameOff, nameLen`: removes an attribute.
        REMOVE_ATTR = 11,
        /// `id, nameOff, nameLen, valOff, valLen`: sets a property the browser keeps apart from the attribute (`value`, `checked`). The page does not write `value` or `checked` into the control a person is in: a browser fact, so the value is theirs until they leave it.
        PROP = 12,
        /// `id`: the node is a box that pointer events report their point against, and whose size is reported by `RESIZE`.
        MARK_BOX = 13,
        /// `id`: the node is no longer a marked box: its pointer points are reported against the box above it (or its own), and its size is not reported (version 6).
        UNMARK_BOX = 14,
        /// `id, width, height, off, len`: the pixels of an image node's canvas, `width * height * 4` bytes of RGBA, row-major, at `off` in the blob; the page sizes the canvas to `width` by `height` and draws them with `putImageData`. Additive at `VERSION` 17: the page and the core ship as one build.
        PIXELS = 15,
    }
}

/// Argument words per opcode, in `op` order (index = opcode - 1).
pub const PATCH_ARGS: [u32; 15] = [5, 5, 3, 1, 1, 2, 2, 6, 5, 3, 3, 5, 1, 1, 5];

/// The first node id of a view. The chrome allocates below it; a view's ids come from a range of
/// its own (plan question 14), `VIEW_NODE_SPAN` ids wide, so a run worker and the editor core never
/// make one id twice.
pub const VIEW_NODE_BASE: u32 = 1 << 24;
/// How many ids one view's range holds.
pub const VIEW_NODE_SPAN: u32 = 1 << 20;

/// Node id of the page's root element; the core allocates every other id.
pub const ROOT_NODE: u32 = 0;
