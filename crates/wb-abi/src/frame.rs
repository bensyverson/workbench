//! The output frame as data, its encoder and a decoder (the decoder is for tests and tools;
//! the page's decoder is `web/abi.js`, generated from the same `schema`).
//!
//! Layout, in little-endian `u32` words: the header (`schema::header::WORDS`), the window's
//! line starts (`WIN_HI - WIN_LO + 1`, UTF-16 offsets, the last closing the window), the spans,
//! the diagnostics, the requests, the patch words, the edit text (UTF-16, padded to a word),
//! the window text (UTF-16, padded), and a blob of bytes (strings are UTF-8) that records
//! point into by offset and length.

use crate::schema::{self as s, header as h, op, stride};

/// FNV-1a over UTF-16 units (one xor and one multiply per unit). The page's `hashUnits` in
/// `web/abi.js` is the same function; both sides hash a well-formed text, so they agree.
pub fn text_hash(units: impl IntoIterator<Item = u16>) -> u32 {
    units
        .into_iter()
        .fold(0x811c_9dc5, |h, u| (h ^ u32::from(u)).wrapping_mul(0x0100_0193))
}

/// A highlight span in UTF-16 units; `kind` is a `schema::span_kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span16 {
    pub start: u32,
    pub end: u32,
    pub kind: u32,
}

/// A diagnostic code (`W001`) as one word: the letter in the top byte, the number in the low 24
/// bits, so `W001` and `A001` differ. A code of no letter and no number is 0.
pub fn pack_code(code: &str) -> u32 {
    let letter = code.bytes().next().filter(u8::is_ascii_alphabetic).map_or(0, u32::from);
    let number: u32 = code
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .unwrap_or(0);
    letter << 24 | (number & 0xff_ffff)
}

/// The code a word from `pack_code` stands for, with the number as at least three digits.
pub fn unpack_code(word: u32) -> String {
    if word == 0 {
        return String::new();
    }
    let letter = char::from((word >> 24) as u8);
    let letter = if letter.is_ascii_alphabetic() {
        letter.to_string()
    } else {
        String::new()
    };
    format!("{letter}{:03}", word & 0xff_ffff)
}

/// A diagnostic with its range in UTF-16 units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag16 {
    pub start: u32,
    pub end: u32,
    /// The code as `pack_code` writes it: its letter in the top byte, its number below.
    pub code: u32,
    /// A `schema::severity`.
    pub severity: u32,
    pub message: String,
}

/// One change to the page's DOM, by node id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Patch {
    Create {
        id: u32,
        parent: u32,
        svg: bool,
        tag: String,
    },
    Attr {
        id: u32,
        name: String,
        value: String,
    },
    Text {
        id: u32,
        text: String,
    },
    Clear {
        id: u32,
    },
    Remove {
        id: u32,
    },
    Listen {
        id: u32,
        event: u32,
    },
    Editor {
        id: u32,
        parent: u32,
    },
    /// A new element before the parent's child `before` (0: last).
    CreateBefore {
        id: u32,
        parent: u32,
        before: u32,
        svg: bool,
        tag: String,
    },
    /// A new text node before the parent's child `before` (0: last).
    TextNode {
        id: u32,
        parent: u32,
        before: u32,
        text: String,
    },
    /// An existing node moved before the parent's child `before` (0: to the end).
    Move {
        id: u32,
        parent: u32,
        before: u32,
    },
    RemoveAttr {
        id: u32,
        name: String,
    },
    /// A property such as an input's `value`, kept apart from its attribute.
    Prop {
        id: u32,
        name: String,
        value: String,
    },
    /// The node is a box pointer events are reported against.
    MarkBox {
        id: u32,
    },
    /// The node is no longer a marked box.
    UnmarkBox {
        id: u32,
    },
    /// The pixels of an image node's canvas: `rgba` is `width * height * 4` bytes, row-major, drawn with `putImageData`.
    /// Shared with the core's value, so a patch costs a copy only where the frame is encoded; the diff makes one only
    /// when the pixels changed.
    Pixels {
        id: u32,
        width: u32,
        height: u32,
        rgba: std::rc::Rc<Vec<u8>>,
    },
}

/// Who performs a request handed over (`schema::performer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Performer {
    Fetch,
    Ask,
    Tool,
}

impl Performer {
    fn word(self) -> u32 {
        match self {
            Performer::Fetch => s::performer::FETCH,
            Performer::Ask => s::performer::ASK,
            Performer::Tool => s::performer::TOOL,
        }
    }

    fn of(word: u32) -> Option<Performer> {
        [Performer::Fetch, Performer::Ask, Performer::Tool]
            .into_iter()
            .find(|p| p.word() == word)
    }
}

/// Something the core asks the host to do. Not `Eq`: audio blocks hold `f32` samples.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// A run keeps `persist` values: read what the page keeps for it and answer `live_kept` (HOST.md `[host.store-places]`).
    KeptLoad,
    /// Keep `bytes`, the JSON object of the Program `program`'s store, in place of what is kept.
    KeptSave {
        program: String,
        bytes: Vec<u8>,
        /// 0 when nobody waits on the write; else the page answers `live_kept_saved(seq, ...)` once it is stored or lost.
        seq: u32,
    },
    /// A note about kept values, for the person: values that are not kept and why, or the fields a document no longer
    /// keeps that were dropped from it to make a write fit (`[host.persist-size]`).
    KeptRefused {
        message: String,
    },
    Timer {
        ms: u32,
    },
    Download {
        name: String,
        mime: u32,
        bytes: Vec<u8>,
        /// Named by the page's `saved(tag, outcome, code)` answer.
        tag: u32,
    },
    /// Decode the picture in `bytes`, its longer side at most `fit` (0 keeps its size); the answer names `tag`.
    Decode {
        bytes: Vec<u8>,
        fit: u32,
        tag: u32,
    },
    /// Write `rgba`, a `width` by `height` picture, as a file (`format` a `schema::picture_format`, `quality` 1 to 100);
    /// the answer names `tag`.
    Encode {
        rgba: Vec<u8>,
        width: u32,
        height: u32,
        format: u32,
        quality: u32,
        tag: u32,
    },
    NeedWasm,
    /// An encoded [`crate::RunJob`] for the run worker.
    Run {
        job: u32,
        bytes: Vec<u8>,
        /// How many run workers thrown away the core had heard of when it made the job: the page drops a job made for
        /// one that is gone.
        worker: u32,
    },
    /// An encoded [`crate::MeasureJob`] for the page to measure; its answer comes back through the core's `measured` call.
    Measure {
        job: u32,
        bytes: Vec<u8>,
    },
    /// The devices some Control of the page takes: the page listens to them (and asks for MIDI) and forwards what they
    /// report as events.
    Devices {
        gamepad: bool,
        midi: bool,
    },
    /// Read `key` from the page's storage; the answer is the core's `stored(tag, status, bytes)`.
    StorageGet {
        key: String,
        tag: u32,
    },
    /// Write `bytes` under `key`; no answer.
    StorageSet {
        key: String,
        bytes: Vec<u8>,
    },
    /// A run's step named a source range (UTF-16 units of `file`'s text, which hashes to `hash`).
    Mark {
        file: String,
        start: u32,
        end: u32,
        hash: u32,
    },
    /// An encoded [`crate::KeyTable`]: this instance's keys, kept by the page.
    Keys {
        bytes: Vec<u8>,
    },
    /// Start or stop the frame loop.
    Frames {
        on: bool,
    },
    /// Whether the live views wait for the page's first gesture (a Control takes keys or a device): the page covers them
    /// while `on`, and its first gesture, which it forwards as `GESTURE`, ends it.
    Locked {
        on: bool,
    },
    /// The run moved to history step `step`, after `moves` timeline moves.
    Step {
        step: u32,
        moves: u32,
    },
    /// A request for its performer `by`: `bytes` an encoded [`crate::LogTail`] of the one entry to remember first,
    /// `tag` names the answer. `call` is what the performer is given, as JSON (`schema::request::PERFORM`).
    Perform {
        tag: u32,
        by: Performer,
        bytes: Vec<u8>,
        call: String,
    },
    /// Ask the page whether it holds a value for `secret`, to be sent to `origin` for `file`, and to ask the person
    /// where it does not (`schema::request::ASK_KEY`); `tag` names the answer.
    AskKey {
        tag: u32,
        file: String,
        origin: String,
        secret: String,
    },
    /// A person opened `file`: the page drops the keys it holds under the name (`schema::request::FORGET_KEYS`).
    ForgetKeys {
        file: String,
    },
    /// Ask the page what `server` lists (`schema::request::LIST_TOOLS`); `tag` names the answer.
    ListTools {
        tag: u32,
        server: String,
    },
    /// An encoded [`crate::LogTail`].
    Log {
        bytes: Vec<u8>,
    },
    /// An encoded [`crate::RunSlots`].
    Slots {
        bytes: Vec<u8>,
    },
    /// A call left work: the page calls `live_continue` in a later task.
    More,
    /// An encoded [`crate::RunReport`] for the editor core: the answer to a job that waited for a recovery's replay.
    Report {
        bytes: Vec<u8>,
    },
    /// Open file `path` of package number `pkg` (1 for the first of the open workbench), whose label is `label`: two packages
    /// may share a label.
    Open {
        label: String,
        pkg: u32,
        path: String,
    },
    /// Ask Claude (`claude.use("sample")`) with `prompt` and the one tool `tool` (a JSON object: `name`, `description`,
    /// `inputSchema`): request `id`. The page calls the core's `agent_text(id, ...)` as the answer grows, `agent_tool(id,
    /// input)` for each call of the tool and `agent_done(id, ...)` or `agent_failed(id, ...)` at the end.
    Sample {
        id: u32,
        prompt: String,
        tool: String,
    },
    /// Abort the `sample` call of request `id`.
    SampleAbort {
        id: u32,
    },
    /// Print `line` to the browser console, at the level of `severity` (a `schema::severity`): one finding of the Diagnostics list.
    Console {
        severity: u32,
        line: String,
    },
    /// A book link's command for the run worker (`control`, `action`, `seek`, `pause`, `resume`), as a `wb:` URL: the editor
    /// core resolved and checked it, and the page hands it to the run worker's `live_book`.
    Book {
        url: String,
    },
    /// The run worker could not do a book link's command: `message` says why, for the editor core to show in the Book pane
    /// (the page hands it to the core's `book_refused`).
    BookRefused {
        message: String,
    },
    /// Say `text` over the page.
    Say {
        text: String,
    },
    /// Keep a GPU program: its GLSL text and an encoded [`crate::GpuTable`] under `id`.
    GpuProgram {
        id: u32,
        glsl: String,
        table: Vec<u8>,
    },
    /// Draw program `program` to canvas node `node` at `width` by `height`; `words` are the uniforms' bits, in the table's order, then each texture's texels (one word for an RGBA8 texel) in the table's order.
    GpuDraw {
        program: u32,
        node: u32,
        width: u32,
        height: u32,
        words: Vec<u32>,
    },
    /// Read the last draw to `node` back as `RGBA32F`; the answer (a [`crate::GpuAnswer`]) names `tag`.
    GpuRead {
        node: u32,
        tag: u32,
    },
    /// What the run plays; all zero when it has no sound (`schema::request::AUDIO_FORMAT`).
    AudioFormat {
        rate: u32,
        channels: u32,
        block: u32,
    },
    /// Blocks of f32 samples for the device: `channels` lists of `block` samples a block, block after block.
    AudioBlocks {
        channels: u32,
        block: u32,
        samples: Vec<f32>,
    },
}

/// An undo or redo step for the editor to apply: replace `del` units at `start`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditStep {
    pub start: u32,
    pub del: u32,
    pub text: Vec<u16>,
    pub caret: u32,
}

/// The lines the frame carries text and spans for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub lo: u32,
    pub hi: u32,
    /// `hi - lo + 1` UTF-16 offsets.
    pub line_starts: Vec<u32>,
    pub text: Vec<u16>,
}

impl Default for Window {
    /// An empty window: no lines, one closing line start.
    fn default() -> Window {
        Window {
            lo: 0,
            hi: 0,
            line_starts: vec![0],
            text: Vec::new(),
        }
    }
}

/// One output frame: everything a call changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub flags: u32,
    pub text_len: u32,
    /// [`text_hash`] of the whole document.
    pub text_hash: u32,
    pub nlines: u32,
    pub window: Window,
    pub spans: Vec<Span16>,
    pub diags: Vec<Diag16>,
    pub patches: Vec<Patch>,
    pub requests: Vec<Request>,
    /// The editor box's step: an undo, a redo, or the shown file's part of a commit.
    pub edit: Option<EditStep>,
    /// A live frame's own edits of the texts (a release, an action's edits), for the editor core as one step.
    pub commits: Vec<crate::Commit>,
    /// The timeline's move count the `commits` were described against (0 on any other frame).
    pub commit_moves: u32,
    pub undo_depth: u32,
    pub redo_depth: u32,
    pub panic: Option<String>,
}

/// Why bytes are not a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Short,
    Version(u32),
    Corrupt(&'static str),
}

#[derive(Default)]
struct Blob(Vec<u8>);

impl Blob {
    fn put(&mut self, bytes: &[u8]) -> (u32, u32) {
        let at = self.0.len() as u32;
        self.0.extend_from_slice(bytes);
        (at, bytes.len() as u32)
    }
}

fn words(out: &mut Vec<u8>, ws: &[u32]) {
    for w in ws {
        out.extend_from_slice(&w.to_le_bytes());
    }
}

fn units(out: &mut Vec<u8>, us: &[u16]) {
    for u in us {
        out.extend_from_slice(&u.to_le_bytes());
    }
    if us.len() % 2 == 1 {
        out.extend_from_slice(&[0, 0]);
    }
}

impl Frame {
    /// Writes the frame into `out` (cleared first).
    pub fn encode(&self, out: &mut Vec<u8>) {
        let mut blob = Blob::default();
        let mut diags = Vec::with_capacity(self.diags.len() * stride::DIAG as usize);
        for d in &self.diags {
            let (off, len) = blob.put(d.message.as_bytes());
            diags.extend_from_slice(&[d.start, d.end, d.code, d.severity, off, len]);
        }
        let mut reqs = Vec::new();
        for r in &self.requests {
            let rec = match r {
                Request::Timer { ms } => [s::request::TIMER, *ms, 0, 0, 0, 0, 0],
                Request::Download { name, mime, bytes, tag } => {
                    let (a, b) = blob.put(name.as_bytes());
                    let (c, d) = blob.put(bytes);
                    [s::request::DOWNLOAD, a, b, c, d, *mime, *tag]
                }
                Request::Decode { bytes, fit, tag } => {
                    let (a, b) = blob.put(bytes);
                    [s::request::DECODE, a, b, *fit, 0, 0, *tag]
                }
                Request::Encode {
                    rgba,
                    width,
                    height,
                    format,
                    quality,
                    tag,
                } => {
                    let (a, b) = blob.put(rgba);
                    [s::request::ENCODE, a, b, *width, *height, format | (quality << 8), *tag]
                }
                Request::NeedWasm => [s::request::NEED_WASM, 0, 0, 0, 0, 0, 0],
                Request::Run { job, bytes, worker } => {
                    let (a, b) = blob.put(bytes);
                    [s::request::RUN, a, b, *job, *worker, 0, 0]
                }
                Request::Devices { gamepad, midi } => {
                    [s::request::DEVICES, u32::from(*gamepad), u32::from(*midi), 0, 0, 0, 0]
                }
                Request::Measure { job, bytes } => {
                    let (a, b) = blob.put(bytes);
                    [s::request::MEASURE, a, b, *job, 0, 0, 0]
                }
                Request::StorageGet { key, tag } => {
                    let (a, b) = blob.put(key.as_bytes());
                    [s::request::STORAGE_GET, a, b, 0, 0, 0, *tag]
                }
                Request::StorageSet { key, bytes } => {
                    let (a, b) = blob.put(key.as_bytes());
                    let (c, d) = blob.put(bytes);
                    [s::request::STORAGE_SET, a, b, c, d, 0, 0]
                }
                Request::Mark { file, start, end, hash } => {
                    let (a, b) = blob.put(file.as_bytes());
                    [s::request::MARK, a, b, *start, *end, *hash, 0]
                }
                Request::Keys { bytes } => {
                    let (a, b) = blob.put(bytes);
                    [s::request::KEYS, a, b, 0, 0, 0, 0]
                }
                Request::Frames { on } => [s::request::FRAMES, u32::from(*on), 0, 0, 0, 0, 0],
                Request::KeptLoad => [s::request::KEPT_LOAD, 0, 0, 0, 0, 0, 0],
                Request::KeptSave { program, bytes, seq } => {
                    let (a, b) = blob.put(program.as_bytes());
                    let (c, d) = blob.put(bytes);
                    [s::request::KEPT_SAVE, a, b, c, d, *seq, 0]
                }
                Request::KeptRefused { message } => {
                    let (a, b) = blob.put(message.as_bytes());
                    [s::request::KEPT_REFUSED, a, b, 0, 0, 0, 0]
                }
                Request::Locked { on } => [s::request::LOCKED, u32::from(*on), 0, 0, 0, 0, 0],
                Request::Step { step, moves } => [s::request::STEP, *step, *moves, 0, 0, 0, 0],
                Request::Perform { tag, by, bytes, call } => {
                    let (a, b) = blob.put(bytes);
                    let (c, d) = blob.put(call.as_bytes());
                    [s::request::PERFORM, a, b, c, d, by.word(), *tag]
                }
                Request::ForgetKeys { file } => {
                    let (a, b) = blob.put(file.as_bytes());
                    [s::request::FORGET_KEYS, a, b, 0, 0, 0, 0]
                }
                Request::AskKey {
                    tag,
                    file,
                    origin,
                    secret,
                } => {
                    let (a, b) = blob.put(file.as_bytes());
                    // neither an origin nor a secret's name holds a space
                    let (c, d) = blob.put(format!("{origin} {secret}").as_bytes());
                    [s::request::ASK_KEY, a, b, c, d, 0, *tag]
                }
                Request::ListTools { tag, server } => {
                    let (a, b) = blob.put(server.as_bytes());
                    [s::request::LIST_TOOLS, a, b, 0, 0, 0, *tag]
                }
                Request::Log { bytes } => {
                    let (a, b) = blob.put(bytes);
                    [s::request::LOG, a, b, 0, 0, 0, 0]
                }
                Request::Slots { bytes } => {
                    let (a, b) = blob.put(bytes);
                    [s::request::SLOTS, a, b, 0, 0, 0, 0]
                }
                Request::More => [s::request::MORE, 0, 0, 0, 0, 0, 0],
                Request::Report { bytes } => {
                    let (a, b) = blob.put(bytes);
                    [s::request::REPORT, a, b, 0, 0, 0, 0]
                }
                Request::Open { label, pkg, path } => {
                    let (a, b) = blob.put(label.as_bytes());
                    let (c, d) = blob.put(path.as_bytes());
                    [s::request::OPEN, a, b, c, d, *pkg, 0]
                }
                Request::Sample { id, prompt, tool } => {
                    let (a, b) = blob.put(prompt.as_bytes());
                    let (c, d) = blob.put(tool.as_bytes());
                    [s::request::SAMPLE, a, b, c, d, *id, 0]
                }
                Request::SampleAbort { id } => [s::request::SAMPLE_ABORT, *id, 0, 0, 0, 0, 0],
                Request::Console { severity, line } => {
                    let (a, b) = blob.put(line.as_bytes());
                    [s::request::CONSOLE, a, b, *severity, 0, 0, 0]
                }
                Request::Book { url } => {
                    let (a, b) = blob.put(url.as_bytes());
                    [s::request::BOOK, a, b, 0, 0, 0, 0]
                }
                Request::BookRefused { message } => {
                    let (a, b) = blob.put(message.as_bytes());
                    [s::request::BOOK_REFUSED, a, b, 0, 0, 0, 0]
                }
                Request::Say { text } => {
                    let (a, b) = blob.put(text.as_bytes());
                    [s::request::SAY, a, b, 0, 0, 0, 0]
                }
                Request::GpuProgram { id, glsl, table } => {
                    let (a, b) = blob.put(glsl.as_bytes());
                    let (c, d) = blob.put(table);
                    [s::request::GPU_PROGRAM, a, b, c, d, *id, 0]
                }
                Request::GpuDraw {
                    program,
                    node,
                    width,
                    height,
                    words,
                } => {
                    let le: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
                    let (e, f) = blob.put(&le);
                    [s::request::GPU_DRAW, *program, *node, *width, *height, e, f]
                }
                Request::GpuRead { node, tag } => [s::request::GPU_READ, *node, *tag, 0, 0, 0, 0],
                Request::AudioFormat { rate, channels, block } => {
                    [s::request::AUDIO_FORMAT, *rate, *channels, *block, 0, 0, 0]
                }
                Request::AudioBlocks {
                    channels,
                    block,
                    samples,
                } => {
                    let le: Vec<u8> = samples.iter().flat_map(|x| x.to_le_bytes()).collect();
                    let (c, d) = blob.put(&le);
                    [s::request::AUDIO_BLOCKS, *channels, *block, c, d, 0, 0]
                }
            };
            reqs.extend_from_slice(&rec);
        }
        let mut patches = Vec::new();
        for p in &self.patches {
            match p {
                Patch::Create { id, parent, svg, tag } => {
                    let (a, b) = blob.put(tag.as_bytes());
                    patches.extend_from_slice(&[op::CREATE, *id, *parent, u32::from(*svg), a, b]);
                }
                Patch::Attr { id, name, value } => {
                    let (a, b) = blob.put(name.as_bytes());
                    let (c, d) = blob.put(value.as_bytes());
                    patches.extend_from_slice(&[op::ATTR, *id, a, b, c, d]);
                }
                Patch::Text { id, text } => {
                    let (a, b) = blob.put(text.as_bytes());
                    patches.extend_from_slice(&[op::TEXT, *id, a, b]);
                }
                Patch::Clear { id } => patches.extend_from_slice(&[op::CLEAR, *id]),
                Patch::Remove { id } => patches.extend_from_slice(&[op::REMOVE, *id]),
                Patch::Listen { id, event } => patches.extend_from_slice(&[op::LISTEN, *id, *event]),
                Patch::Editor { id, parent } => patches.extend_from_slice(&[op::EDITOR, *id, *parent]),
                Patch::CreateBefore {
                    id,
                    parent,
                    before,
                    svg,
                    tag,
                } => {
                    let (a, b) = blob.put(tag.as_bytes());
                    patches.extend_from_slice(&[op::CREATE_BEFORE, *id, *parent, *before, u32::from(*svg), a, b]);
                }
                Patch::TextNode {
                    id,
                    parent,
                    before,
                    text,
                } => {
                    let (a, b) = blob.put(text.as_bytes());
                    patches.extend_from_slice(&[op::TEXT_NODE, *id, *parent, *before, a, b]);
                }
                Patch::Move { id, parent, before } => {
                    patches.extend_from_slice(&[op::MOVE, *id, *parent, *before]);
                }
                Patch::RemoveAttr { id, name } => {
                    let (a, b) = blob.put(name.as_bytes());
                    patches.extend_from_slice(&[op::REMOVE_ATTR, *id, a, b]);
                }
                Patch::Prop { id, name, value } => {
                    let (a, b) = blob.put(name.as_bytes());
                    let (c, d) = blob.put(value.as_bytes());
                    patches.extend_from_slice(&[op::PROP, *id, a, b, c, d]);
                }
                Patch::MarkBox { id } => patches.extend_from_slice(&[op::MARK_BOX, *id]),
                Patch::UnmarkBox { id } => patches.extend_from_slice(&[op::UNMARK_BOX, *id]),
                Patch::Pixels {
                    id,
                    width,
                    height,
                    rgba,
                } => {
                    let (a, b) = blob.put(rgba);
                    patches.extend_from_slice(&[op::PIXELS, *id, *width, *height, a, b]);
                }
            }
        }
        let (panic_off, panic_len) = self.panic.as_ref().map_or((0, 0), |m| blob.put(m.as_bytes()));
        let (commits_off, commits_len) = if self.commits.is_empty() {
            (0, 0)
        } else {
            blob.put(&crate::encode_commits(&self.commits))
        };
        let edit_text: &[u16] = self.edit.as_ref().map_or(&[], |e| &e.text);
        let mut head = [0u32; h::WORDS as usize];
        head[h::VERSION as usize] = s::VERSION;
        head[h::FLAGS as usize] = self.flags | if self.edit.is_some() { s::flags::HAS_EDIT } else { 0 };
        head[h::TEXT_LEN as usize] = self.text_len;
        head[h::TEXT_HASH as usize] = self.text_hash;
        head[h::COMMIT_MOVES as usize] = self.commit_moves;
        head[h::COMMITS_OFF as usize] = commits_off;
        head[h::COMMITS_LEN as usize] = commits_len;
        head[h::NLINES as usize] = self.nlines;
        head[h::WIN_LO as usize] = self.window.lo;
        head[h::WIN_HI as usize] = self.window.hi;
        head[h::N_SPANS as usize] = self.spans.len() as u32;
        head[h::N_DIAGS as usize] = self.diags.len() as u32;
        head[h::PATCH_WORDS as usize] = patches.len() as u32;
        head[h::N_REQUESTS as usize] = self.requests.len() as u32;
        head[h::BLOB_BYTES as usize] = blob.0.len() as u32;
        head[h::EDIT_START as usize] = self.edit.as_ref().map_or(0, |e| e.start);
        head[h::EDIT_DEL as usize] = self.edit.as_ref().map_or(0, |e| e.del);
        head[h::EDIT_INS as usize] = edit_text.len() as u32;
        head[h::CARET as usize] = self.edit.as_ref().map_or(s::sentinel::NO_CARET, |e| e.caret);
        head[h::UNDO_DEPTH as usize] = self.undo_depth;
        head[h::REDO_DEPTH as usize] = self.redo_depth;
        head[h::WIN_TEXT as usize] = self.window.text.len() as u32;
        head[h::PANIC_OFF as usize] = panic_off;
        head[h::PANIC_LEN as usize] = panic_len;
        out.clear();
        words(out, &head);
        words(out, &self.window.line_starts);
        for sp in &self.spans {
            words(out, &[sp.start, sp.end, sp.kind]);
        }
        words(out, &diags);
        words(out, &reqs);
        words(out, &patches);
        units(out, edit_text);
        units(out, &self.window.text);
        out.extend_from_slice(&blob.0);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }

    /// Reads a frame back. It rejects a frame of another version or one that does not fit.
    pub fn decode(bytes: &[u8]) -> Result<Frame, DecodeError> {
        let mut r = Reader { bytes, at: 0 };
        let head: Vec<u32> = (0..h::WORDS).map(|_| r.word()).collect::<Result<_, _>>()?;
        let g = |i: u32| head[i as usize];
        if g(h::VERSION) != s::VERSION {
            return Err(DecodeError::Version(g(h::VERSION)));
        }
        let has_edit = g(h::FLAGS) & s::flags::HAS_EDIT != 0;
        let nline_words = g(h::WIN_HI)
            .checked_sub(g(h::WIN_LO))
            .and_then(|n| n.checked_add(1))
            .ok_or(DecodeError::Corrupt("window"))?;
        let line_starts = r.words(nline_words)?;
        let counted = |count: u32, per: u32| count.checked_mul(per).ok_or(DecodeError::Corrupt("count"));
        let sp = r.words(counted(g(h::N_SPANS), stride::SPAN)?)?;
        let dg = r.words(counted(g(h::N_DIAGS), stride::DIAG)?)?;
        let rq = r.words(counted(g(h::N_REQUESTS), stride::REQUEST)?)?;
        let pw = r.words(g(h::PATCH_WORDS))?;
        let edit_text = r.units(g(h::EDIT_INS))?;
        let win_text = r.units(g(h::WIN_TEXT))?;
        let blob = r.rest(g(h::BLOB_BYTES))?;
        let text = |off: u32, len: u32| -> Result<String, DecodeError> {
            let b = blob
                .get(off as usize..off as usize + len as usize)
                .ok_or(DecodeError::Corrupt("blob range"))?;
            String::from_utf8(b.to_vec()).map_err(|_| DecodeError::Corrupt("utf-8"))
        };
        let spans = sp
            .chunks(stride::SPAN as usize)
            .map(|c| Span16 {
                start: c[0],
                end: c[1],
                kind: c[2],
            })
            .collect();
        let mut diags = Vec::new();
        for c in dg.chunks(stride::DIAG as usize) {
            diags.push(Diag16 {
                start: c[0],
                end: c[1],
                code: c[2],
                severity: c[3],
                message: text(c[4], c[5])?,
            });
        }
        let mut requests = Vec::new();
        let ranged = |off: u32, len: u32| -> Result<&[u8], DecodeError> {
            let o = off as usize;
            let end = o.checked_add(len as usize).ok_or(DecodeError::Corrupt("blob range"))?;
            blob.get(o..end).ok_or(DecodeError::Corrupt("blob range"))
        };
        for c in rq.chunks(stride::REQUEST as usize) {
            requests.push(match c[0] {
                s::request::TIMER => Request::Timer { ms: c[1] },
                s::request::DOWNLOAD => Request::Download {
                    name: text(c[1], c[2])?,
                    mime: c[5],
                    bytes: ranged(c[3], c[4])?.to_vec(),
                    tag: c[6],
                },
                s::request::DECODE => Request::Decode {
                    bytes: ranged(c[1], c[2])?.to_vec(),
                    fit: c[3],
                    tag: c[6],
                },
                s::request::ENCODE => Request::Encode {
                    rgba: ranged(c[1], c[2])?.to_vec(),
                    width: c[3],
                    height: c[4],
                    format: c[5] & 0xff,
                    quality: c[5] >> 8,
                    tag: c[6],
                },
                s::request::NEED_WASM => Request::NeedWasm,
                s::request::RUN => Request::Run {
                    job: c[3],
                    worker: c[4],
                    bytes: ranged(c[1], c[2])?.to_vec(),
                },
                s::request::DEVICES => Request::Devices {
                    gamepad: c[1] != 0,
                    midi: c[2] != 0,
                },
                s::request::MEASURE => Request::Measure {
                    job: c[3],
                    bytes: ranged(c[1], c[2])?.to_vec(),
                },
                s::request::STORAGE_GET => Request::StorageGet {
                    key: text(c[1], c[2])?,
                    tag: c[6],
                },
                s::request::STORAGE_SET => Request::StorageSet {
                    key: text(c[1], c[2])?,
                    bytes: ranged(c[3], c[4])?.to_vec(),
                },
                s::request::MARK => Request::Mark {
                    file: text(c[1], c[2])?,
                    start: c[3],
                    end: c[4],
                    hash: c[5],
                },
                s::request::KEYS => Request::Keys {
                    bytes: ranged(c[1], c[2])?.to_vec(),
                },
                s::request::FRAMES => Request::Frames { on: c[1] != 0 },
                s::request::KEPT_LOAD => Request::KeptLoad,
                s::request::KEPT_SAVE => Request::KeptSave {
                    program: text(c[1], c[2])?,
                    bytes: ranged(c[3], c[4])?.to_vec(),
                    seq: c[5],
                },
                s::request::KEPT_REFUSED => Request::KeptRefused {
                    message: text(c[1], c[2])?,
                },
                s::request::LOCKED => Request::Locked { on: c[1] != 0 },
                s::request::STEP => Request::Step {
                    step: c[1],
                    moves: c[2],
                },
                s::request::ASK_KEY => {
                    let to = text(c[3], c[4])?;
                    let (origin, secret) = to.split_once(' ').ok_or(DecodeError::Corrupt("a key's question"))?;
                    Request::AskKey {
                        file: text(c[1], c[2])?,
                        origin: origin.to_string(),
                        secret: secret.to_string(),
                        tag: c[6],
                    }
                }
                s::request::FORGET_KEYS => Request::ForgetKeys {
                    file: text(c[1], c[2])?,
                },
                s::request::LIST_TOOLS => Request::ListTools {
                    server: text(c[1], c[2])?,
                    tag: c[6],
                },
                s::request::PERFORM => Request::Perform {
                    by: Performer::of(c[5]).ok_or(DecodeError::Corrupt("performer"))?,
                    bytes: ranged(c[1], c[2])?.to_vec(),
                    call: text(c[3], c[4])?,
                    tag: c[6],
                },
                s::request::LOG => Request::Log {
                    bytes: ranged(c[1], c[2])?.to_vec(),
                },
                s::request::SLOTS => Request::Slots {
                    bytes: ranged(c[1], c[2])?.to_vec(),
                },
                s::request::MORE => Request::More,
                s::request::REPORT => Request::Report {
                    bytes: ranged(c[1], c[2])?.to_vec(),
                },
                s::request::OPEN => Request::Open {
                    label: text(c[1], c[2])?,
                    pkg: c[5],
                    path: text(c[3], c[4])?,
                },
                s::request::SAMPLE => Request::Sample {
                    id: c[5],
                    prompt: text(c[1], c[2])?,
                    tool: text(c[3], c[4])?,
                },
                s::request::SAMPLE_ABORT => Request::SampleAbort { id: c[1] },
                s::request::CONSOLE => Request::Console {
                    severity: c[3],
                    line: text(c[1], c[2])?,
                },
                s::request::BOOK => Request::Book { url: text(c[1], c[2])? },
                s::request::BOOK_REFUSED => Request::BookRefused {
                    message: text(c[1], c[2])?,
                },
                s::request::SAY => Request::Say {
                    text: text(c[1], c[2])?,
                },
                s::request::GPU_PROGRAM => Request::GpuProgram {
                    id: c[5],
                    glsl: text(c[1], c[2])?,
                    table: ranged(c[3], c[4])?.to_vec(),
                },
                s::request::GPU_DRAW => {
                    let raw = ranged(c[5], c[6])?;
                    if raw.len() % 4 != 0 {
                        return Err(DecodeError::Corrupt("uniform words"));
                    }
                    Request::GpuDraw {
                        program: c[1],
                        node: c[2],
                        width: c[3],
                        height: c[4],
                        words: raw.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect(),
                    }
                }
                s::request::GPU_READ => Request::GpuRead { node: c[1], tag: c[2] },
                s::request::AUDIO_FORMAT => Request::AudioFormat {
                    rate: c[1],
                    channels: c[2],
                    block: c[3],
                },
                s::request::AUDIO_BLOCKS => {
                    let raw = ranged(c[3], c[4])?;
                    let per_block = u64::from(c[1]) * u64::from(c[2]) * 4;
                    if !raw.len().is_multiple_of(4) || (per_block > 0 && !(raw.len() as u64).is_multiple_of(per_block))
                    {
                        return Err(DecodeError::Corrupt("audio samples"));
                    }
                    Request::AudioBlocks {
                        channels: c[1],
                        block: c[2],
                        samples: raw.as_chunks::<4>().0.iter().map(|w| f32::from_le_bytes(*w)).collect(),
                    }
                }
                _ => return Err(DecodeError::Corrupt("request kind")),
            });
        }
        let patches = decode_patches(&pw, &text, &ranged)?;
        let edit = has_edit.then(|| EditStep {
            start: g(h::EDIT_START),
            del: g(h::EDIT_DEL),
            text: edit_text,
            caret: g(h::CARET),
        });
        Ok(Frame {
            flags: g(h::FLAGS) & !s::flags::HAS_EDIT,
            text_len: g(h::TEXT_LEN),
            text_hash: g(h::TEXT_HASH),
            nlines: g(h::NLINES),
            window: Window {
                lo: g(h::WIN_LO),
                hi: g(h::WIN_HI),
                line_starts,
                text: win_text,
            },
            spans,
            diags,
            patches,
            requests,
            edit,
            commits: match g(h::COMMITS_LEN) {
                0 => Vec::new(),
                len => {
                    let off = g(h::COMMITS_OFF) as usize;
                    let b = blob
                        .get(off..off + len as usize)
                        .ok_or(DecodeError::Corrupt("commits"))?;
                    crate::decode_commits(b).ok_or(DecodeError::Corrupt("commits"))?
                }
            },
            commit_moves: g(h::COMMIT_MOVES),
            undo_depth: g(h::UNDO_DEPTH),
            redo_depth: g(h::REDO_DEPTH),
            panic: (g(h::PANIC_LEN) > 0)
                .then(|| text(g(h::PANIC_OFF), g(h::PANIC_LEN)))
                .transpose()?,
        })
    }
}

fn decode_patches<'b>(
    pw: &[u32],
    text: &dyn Fn(u32, u32) -> Result<String, DecodeError>,
    ranged: &dyn Fn(u32, u32) -> Result<&'b [u8], DecodeError>,
) -> Result<Vec<Patch>, DecodeError> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < pw.len() {
        let code = pw[i];
        let argc = *s::PATCH_ARGS
            .get((code as usize).wrapping_sub(1))
            .ok_or(DecodeError::Corrupt("opcode"))? as usize;
        let a = pw.get(i + 1..i + 1 + argc).ok_or(DecodeError::Corrupt("patch"))?;
        out.push(match code {
            op::CREATE => Patch::Create {
                id: a[0],
                parent: a[1],
                svg: a[2] != 0,
                tag: text(a[3], a[4])?,
            },
            op::ATTR => Patch::Attr {
                id: a[0],
                name: text(a[1], a[2])?,
                value: text(a[3], a[4])?,
            },
            op::TEXT => Patch::Text {
                id: a[0],
                text: text(a[1], a[2])?,
            },
            op::CLEAR => Patch::Clear { id: a[0] },
            op::REMOVE => Patch::Remove { id: a[0] },
            op::LISTEN => Patch::Listen { id: a[0], event: a[1] },
            op::EDITOR => Patch::Editor { id: a[0], parent: a[1] },
            op::CREATE_BEFORE => Patch::CreateBefore {
                id: a[0],
                parent: a[1],
                before: a[2],
                svg: a[3] != 0,
                tag: text(a[4], a[5])?,
            },
            op::TEXT_NODE => Patch::TextNode {
                id: a[0],
                parent: a[1],
                before: a[2],
                text: text(a[3], a[4])?,
            },
            op::MOVE => Patch::Move {
                id: a[0],
                parent: a[1],
                before: a[2],
            },
            op::REMOVE_ATTR => Patch::RemoveAttr {
                id: a[0],
                name: text(a[1], a[2])?,
            },
            op::PROP => Patch::Prop {
                id: a[0],
                name: text(a[1], a[2])?,
                value: text(a[3], a[4])?,
            },
            op::MARK_BOX => Patch::MarkBox { id: a[0] },
            op::UNMARK_BOX => Patch::UnmarkBox { id: a[0] },
            op::PIXELS => {
                let bytes = ranged(a[3], a[4])?;
                if u64::from(a[1]) * u64::from(a[2]) * 4 != bytes.len() as u64 {
                    return Err(DecodeError::Corrupt("pixels"));
                }
                Patch::Pixels {
                    id: a[0],
                    width: a[1],
                    height: a[2],
                    rgba: std::rc::Rc::new(bytes.to_vec()),
                }
            }
            _ => return Err(DecodeError::Corrupt("opcode")),
        });
        i += 1 + argc;
    }
    Ok(out)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        let b = self.bytes.get(self.at..self.at + n).ok_or(DecodeError::Short)?;
        self.at += n;
        Ok(b)
    }
    fn word(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| DecodeError::Short)?,
        ))
    }
    fn words(&mut self, n: u32) -> Result<Vec<u32>, DecodeError> {
        (0..n).map(|_| self.word()).collect()
    }
    fn units(&mut self, n: u32) -> Result<Vec<u16>, DecodeError> {
        let padded = (n as usize).div_ceil(2) * 4;
        let b = self.take(padded)?;
        Ok(b.as_chunks::<2>()
            .0
            .iter()
            .take(n as usize)
            .map(|c| u16::from_le_bytes(*c))
            .collect())
    }
    fn rest(&mut self, n: u32) -> Result<&[u8], DecodeError> {
        self.take(n as usize)
    }
}
