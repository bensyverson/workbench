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
pub const VERSION: u32 = 4;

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
    /// Event kinds the page forwards, by node id.
    event {
        CLICK = 1,
        /// `value` is the chosen option's index.
        CHANGE = 2,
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
    }
}

/// Argument words per opcode, in `op` order (index = opcode - 1).
pub const PATCH_ARGS: [u32; 7] = [5, 5, 3, 1, 1, 2, 2];

/// Node id of the page's root element; the core allocates every other id.
pub const ROOT_NODE: u32 = 0;
