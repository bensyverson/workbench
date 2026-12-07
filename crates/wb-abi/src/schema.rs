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
pub const VERSION: u32 = 8;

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
        /// Wrapping words; one more than the last field.
        WORDS = 21,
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
    }
}

table! {
    /// A diagnostic's severity word.
    severity {
        ERROR = 0,
        WARNING = 1,
    }
}

table! {
    /// Words per record in each section.
    stride {
        SPAN = 3,
        DIAG = 6,
        REQUEST = 6,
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
        /// Hand the bytes (`a` offset, `b` length in the blob) to the run worker as its job, tagged `c`; its report goes to `apply_report`, or `run_failed(c, message)` if the worker died.
        RUN = 4,
        /// Stop the run in flight (terminate the run worker and start a fresh one): the text it was given is stale.
        CANCEL_RUN = 5,
        /// Measure strings in the page: `a`/`b` the encoded `MeasureJob` (blob offset, length), `c` its tag. The page answers with `MeasureAnswer` bytes through the core's `measured` call (version 6). At most one in a frame.
        MEASURE = 6,
        /// Listen to the devices a Control takes (`web/devices.js`) and forward what they report as `GAMEPAD` and `MIDI` events: `a` is 1 for a gamepad, `b` is 1 for MIDI (version 8). The page asks for MIDI only on this.
        DEVICES = 7,
    }
}

table! {
    /// What a download's bytes are, for its `Blob`'s type.
    mime {
        HTML = 0,
        TEXT = 1,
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
    /// Word indices of a `Seen` (little-endian words): what the page sees of a view's box at a pointer's release. Three
    /// boxes follow the flags, each as `f32` left, top, right, bottom in CSS pixels from the marked box's top left.
    seen_words {
        FLAGS = 0,
        /// The view's own box, less what scrolling and clipping elements and the window cut off.
        VIEW = 1,
        /// The same for a view with no frame, which is also what it draws outside its box.
        OVERFLOW = 5,
        /// The box a host marked as holding the view, cut the same way (valid when `seen_flags::HAS_AREA` is set).
        AREA = 9,
        WORDS = 13,
    }
}

table! {
    /// Bits of a `Seen`'s flags word.
    seen_flags {
        HAS_AREA = 1,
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
    }
}

/// Argument words per opcode, in `op` order (index = opcode - 1).
pub const PATCH_ARGS: [u32; 14] = [5, 5, 3, 1, 1, 2, 2, 6, 5, 3, 3, 5, 1, 1];

/// The first node id of a view. The chrome allocates below it; a view's ids come from a range of
/// its own (plan question 14), `VIEW_NODE_SPAN` ids wide, so a run worker and the editor core never
/// make one id twice.
pub const VIEW_NODE_BASE: u32 = 1 << 24;
/// How many ids one view's range holds.
pub const VIEW_NODE_SPAN: u32 = 1 << 20;

/// Node id of the page's root element; the core allocates every other id.
pub const ROOT_NODE: u32 = 0;
