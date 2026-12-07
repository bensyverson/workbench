//! Writes `web/abi.js`: the frame's constants from `schema` and the decoder for the layout
//! `frame.rs` documents. A test fails when the committed file differs from this output.

use crate::schema as s;
use std::fmt::Write;

/// Group name in JS, and its table.
const GROUPS: [(&str, &[(&str, u32)]); 16] = [
    ("HEADER", s::header::ALL),
    ("FLAGS", s::flags::ALL),
    ("SENTINEL", s::sentinel::ALL),
    ("SPAN_KIND", s::span_kind::ALL),
    ("SEVERITY", s::severity::ALL),
    ("STRIDE", s::stride::ALL),
    ("REQUEST", s::request::ALL),
    ("MIME", s::mime::ALL),
    ("EVENT", s::event::ALL),
    ("MODS", s::mods::ALL),
    ("EVENT_WORDS", s::event_words::ALL),
    ("SEEN_WORDS", s::seen_words::ALL),
    ("SEEN_FLAGS", s::seen_flags::ALL),
    ("MEASURE_KIND", s::measure_kind::ALL),
    ("MEASURE_WORDS", s::measure_words::ALL),
    ("OP", s::op::ALL),
];

const DECODER: &str = r#"
/**
 * A decoded frame. The arrays are views into the frame's buffer, not copies.
 * @typedef {object} Frame
 * @property {number} flags
 * @property {number} textLen the document's length in UTF-16 units
 * @property {number} textHash `hashUnits` of the whole document
 * @property {number} nlines
 * @property {number} winLo
 * @property {number} winHi
 * @property {Uint32Array} lineStarts
 * @property {Uint32Array} spans start, end, kind per span
 * @property {Uint32Array} diags start, end, code word (see `codeText`), severity, message offset, message length per diagnostic
 * @property {Uint32Array} requests
 * @property {Uint32Array} patches
 * @property {boolean} hasEdit
 * @property {number} editStart
 * @property {number} editDel
 * @property {string} editText
 * @property {number} caret
 * @property {number} undoDepth
 * @property {number} redoDepth
 * @property {string} windowText
 * @property {Uint8Array} blob
 * @property {string} panic
 * @property {(off: number, len: number) => string} str a blob string
 */

/**
 * FNV-1a over UTF-16 units: the core's `wb_abi::text_hash`. An unpaired surrogate counts as
 * U+FFFD, as it does where the core reads it, so a text the core would normalize hashes alike.
 * @param {string} s
 */
export function hashUnits(s) {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    let u = s.charCodeAt(i);
    if (u >= 0xd800 && u <= 0xdbff) {
      const n = s.charCodeAt(i + 1);
      if (n >= 0xdc00 && n <= 0xdfff) {
        h = Math.imul(h ^ u, 0x01000193);
        u = n;
        i++;
      } else u = 0xfffd;
    } else if (u >= 0xdc00 && u <= 0xdfff) u = 0xfffd;
    h = Math.imul(h ^ u, 0x01000193);
  }
  return h >>> 0;
}

/**
 * A diagnostic's code word as written (`W001`): the letter in the top byte, the number below.
 * @param {number} word
 */
export function codeText(word) {
  if (!word) return "";
  const letter = String.fromCharCode(word >>> 24);
  return (/[A-Za-z]/.test(letter) ? letter : "") + String(word & 0xffffff).padStart(3, "0");
}

/**
 * What the page tells the core of an event on a view's node: the core's `wb_abi::Event`, as words.
 * @typedef {object} ViewEvent
 * @property {number} node the node the listener was added to
 * @property {number} target the element that was hit
 * @property {number} kind an `EVENT` kind
 * @property {number} [mods] `MODS` bits
 * @property {number} [pointer]
 * @property {number} [x] CSS pixels from the marked box's top left
 * @property {number} [y]
 * @property {number} [boxW] that box's size
 * @property {number} [boxH]
 * @property {string} [value] a native control's value as text
 * @property {number[]} [under] the ids of the core's nodes painted under the pointer, top first
 */

/**
 * @param {ViewEvent} e
 * @returns {Uint8Array}
 */
export function encodeEvent(e) {
  const value = e.value ? new TextEncoder().encode(e.value) : new Uint8Array(0);
  const under = e.under ?? [];
  const head = (EVENT_WORDS.WORDS + under.length) * 4;
  const buf = new ArrayBuffer(head + Math.ceil(value.length / 4) * 4);
  const w = new Uint32Array(buf);
  const f = new Float32Array(buf);
  w[EVENT_WORDS.NODE] = e.node;
  w[EVENT_WORDS.TARGET] = e.target;
  w[EVENT_WORDS.KIND] = e.kind;
  w[EVENT_WORDS.MODS] = e.mods ?? 0;
  w[EVENT_WORDS.POINTER] = e.pointer ?? 0;
  f[EVENT_WORDS.X] = e.x ?? 0;
  f[EVENT_WORDS.Y] = e.y ?? 0;
  f[EVENT_WORDS.BOX_W] = e.boxW ?? 0;
  f[EVENT_WORDS.BOX_H] = e.boxH ?? 0;
  w[EVENT_WORDS.VALUE_LEN] = value.length;
  w[EVENT_WORDS.UNDER_LEN] = under.length;
  under.forEach((id, i) => { w[EVENT_WORDS.WORDS + i] = id; });
  new Uint8Array(buf, head).set(value);
  return new Uint8Array(buf);
}

/**
 * A box in the pointer's own space: CSS pixels from the marked box's top left.
 * @typedef {{ left: number, top: number, right: number, bottom: number }} Box
 */

/**
 * What the page sees of a view at a release: the core's `wb_abi::Seen`, as words.
 * @param {{ view: Box, overflow: Box, area: Box | null }} s
 * @returns {Uint8Array}
 */
export function encodeSeen(s) {
  const buf = new ArrayBuffer(SEEN_WORDS.WORDS * 4);
  const w = new Uint32Array(buf);
  const f = new Float32Array(buf);
  /** @param {number} at @param {Box} b */
  const put = (at, b) => { f[at] = b.left; f[at + 1] = b.top; f[at + 2] = b.right; f[at + 3] = b.bottom; };
  w[SEEN_WORDS.FLAGS] = s.area ? SEEN_FLAGS.HAS_AREA : 0;
  put(SEEN_WORDS.VIEW, s.view);
  put(SEEN_WORDS.OVERFLOW, s.overflow);
  if (s.area) put(SEEN_WORDS.AREA, s.area);
  return new Uint8Array(buf);
}

const utf8 = new TextDecoder();
const utf16 = new TextDecoder("utf-16le");

/**
 * What the core asks the page to measure: the core's `wb_abi::MeasureJob`, read from the bytes of a `MEASURE` request.
 * @typedef {object} MeasureAsk
 * @property {string} face a CSS `font` shorthand
 * @property {string} text
 */

/**
 * @param {Uint8Array} bytes
 * @returns {{ job: number, asks: MeasureAsk[] }}
 */
export function readMeasure(bytes) {
  const w = new Uint32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + (bytes.byteLength & ~3)));
  if (w[MEASURE_WORDS.VERSION] !== VERSION) throw new Error(`measure version ${w[MEASURE_WORDS.VERSION]}, expected ${VERSION}`);
  if (w[MEASURE_WORDS.KIND] !== MEASURE_KIND.ASK) throw new Error("not a measure job");
  const count = w[MEASURE_WORDS.COUNT];
  let at = MEASURE_WORDS.WORDS * 4 + count * 8;
  if (at > bytes.length) throw new Error("malformed measure job: lengths run past the end");
  const take = (/** @type {number} */ n) => {
    if (at + n > bytes.length) throw new Error("malformed measure job: a string runs past the end");
    const s = utf8.decode(bytes.subarray(at, at + n));
    at += n;
    return s;
  };
  const asks = [];
  for (let i = 0; i < count; i++) {
    const faceLen = w[MEASURE_WORDS.WORDS + 2 * i], textLen = w[MEASURE_WORDS.WORDS + 2 * i + 1];
    asks.push({ face: take(faceLen), text: take(textLen) });
  }
  return { job: w[MEASURE_WORDS.JOB], asks };
}

/**
 * The widths that answer a job, as the core's `wb_abi::MeasureAnswer` reads them.
 * @param {number} job the job's tag
 * @param {ArrayLike<number>} widths CSS pixels, one for each ask in its order
 * @returns {Uint8Array}
 */
export function encodeWidths(job, widths) {
  const buf = new ArrayBuffer((MEASURE_WORDS.WORDS + widths.length) * 4);
  const w = new Uint32Array(buf);
  w[MEASURE_WORDS.VERSION] = VERSION;
  w[MEASURE_WORDS.KIND] = MEASURE_KIND.ANSWER;
  w[MEASURE_WORDS.JOB] = job;
  w[MEASURE_WORDS.COUNT] = widths.length;
  new Float32Array(buf, MEASURE_WORDS.WORDS * 4).set(widths);
  return new Uint8Array(buf);
}

/**
 * Reads one output frame.
 * @param {ArrayBuffer} buf
 * @returns {Frame}
 */
export function readFrame(buf) {
  const w = new Uint32Array(buf);
  if (w[HEADER.VERSION] !== VERSION) throw new Error(`frame version ${w[HEADER.VERSION]}, expected ${VERSION}`);
  if (w.length < HEADER.WORDS) throw new Error("malformed frame: shorter than its header");
  const g = (/** @type {number} */ i) => w[i];
  let at = HEADER.WORDS;
  const take = (/** @type {number} */ n) => {
    if (at + n > w.length) throw new Error("malformed frame: a table runs past the end");
    const v = w.subarray(at, at + n);
    at += n;
    return v;
  };
  const winLo = g(HEADER.WIN_LO), winHi = g(HEADER.WIN_HI);
  if (winHi < winLo) throw new Error("malformed frame: the window ends before it starts");
  const lineStarts = take(winHi - winLo + 1);
  const spans = take(g(HEADER.N_SPANS) * STRIDE.SPAN);
  const diags = take(g(HEADER.N_DIAGS) * STRIDE.DIAG);
  const requests = take(g(HEADER.N_REQUESTS) * STRIDE.REQUEST);
  const patches = take(g(HEADER.PATCH_WORDS));
  const units = (/** @type {number} */ n) => {
    const text = n ? utf16.decode(new Uint16Array(buf, at * 4, n)) : "";
    at += Math.ceil(n / 2);
    return text;
  };
  const editText = units(g(HEADER.EDIT_INS));
  const windowText = units(g(HEADER.WIN_TEXT));
  const blob = new Uint8Array(buf, at * 4, g(HEADER.BLOB_BYTES));
  const str = (/** @type {number} */ off, /** @type {number} */ len) => {
    if (off + len > blob.length) throw new Error("malformed frame: a string runs past the blob");
    return utf8.decode(blob.subarray(off, off + len));
  };
  return {
    flags: g(HEADER.FLAGS), textLen: g(HEADER.TEXT_LEN), textHash: g(HEADER.TEXT_HASH), nlines: g(HEADER.NLINES), winLo, winHi,
    lineStarts, spans, diags, requests, patches,
    hasEdit: (g(HEADER.FLAGS) & FLAGS.HAS_EDIT) !== 0,
    editStart: g(HEADER.EDIT_START), editDel: g(HEADER.EDIT_DEL), editText, caret: g(HEADER.CARET),
    undoDepth: g(HEADER.UNDO_DEPTH), redoDepth: g(HEADER.REDO_DEPTH),
    windowText, blob, str,
    panic: g(HEADER.PANIC_LEN) ? str(g(HEADER.PANIC_OFF), g(HEADER.PANIC_LEN)) : "",
  };
}
"#;

/// The text of `web/abi.js`.
pub fn abi_js() -> String {
    let mut out = String::from(
        "// Generated by `cargo run -p wb-abi --example gen_abi > web/abi.js` from crates/wb-abi/src/schema.rs.\n\
         // Do not edit: crates/wb-abi's staleness test fails when this file differs from the generator's output.\n",
    );
    let _ = writeln!(out, "\nexport const VERSION = {};", s::VERSION);
    let _ = writeln!(out, "export const ROOT_NODE = {};", s::ROOT_NODE);
    let _ = writeln!(out, "export const VIEW_NODE_BASE = {};", s::VIEW_NODE_BASE);
    let _ = writeln!(out, "export const VIEW_NODE_SPAN = {};", s::VIEW_NODE_SPAN);
    let args: Vec<String> = s::PATCH_ARGS.iter().map(u32::to_string).collect();
    let _ = writeln!(
        out,
        "/** Argument words per patch opcode, indexed by opcode - 1. */\nexport const PATCH_ARGS = [{}];",
        args.join(", ")
    );
    for (name, table) in GROUPS {
        let fields: Vec<String> = table.iter().map(|(n, v)| format!("{n}: {v}")).collect();
        let _ = writeln!(out, "export const {name} = Object.freeze({{ {} }});", fields.join(", "));
    }
    out.push_str(DECODER);
    out
}
