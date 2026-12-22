//! Writes `web/abi.js`: the frame's constants from `schema` and the decoder for the layout
//! `frame.rs` documents. A test fails when the committed file differs from this output.

use crate::schema as s;
use std::fmt::Write;

/// Group name in JS, and its table.
const GROUPS: [(&str, &[(&str, u32)]); 26] = [
    ("KEY_VALUE", s::key_value::ALL),
    ("HEADER", s::header::ALL),
    ("FLAGS", s::flags::ALL),
    ("SENTINEL", s::sentinel::ALL),
    ("SPAN_KIND", s::span_kind::ALL),
    ("SEVERITY", s::severity::ALL),
    ("STRIDE", s::stride::ALL),
    ("REQUEST", s::request::ALL),
    ("PERFORMER", s::performer::ALL),
    ("MIME", s::mime::ALL),
    ("EVENT", s::event::ALL),
    ("MODS", s::mods::ALL),
    ("EVENT_WORDS", s::event_words::ALL),
    ("SEEN_WORDS", s::seen_words::ALL),
    ("MEASURE_KIND", s::measure_kind::ALL),
    ("MEASURE_WORDS", s::measure_words::ALL),
    ("OP", s::op::ALL),
    ("STORE_STATUS", s::store_status::ALL),
    ("SAVE_OUTCOME", s::save_outcome::ALL),
    ("PICTURE_FORMAT", s::picture_format::ALL),
    ("PICTURE_OUTCOME", s::picture_outcome::ALL),
    ("KEY_MODS", s::key_mods::ALL),
    ("GPU_TYPE", s::gpu_type::ALL),
    ("GPU_ANSWER", s::gpu_answer::ALL),
    ("GPU_TEXTURE_FORMAT", s::gpu_texture_format::ALL),
    ("MESSAGE_KIND", s::message_kind::ALL),
];

/// Groups of text constants: the JS object holds strings.
const STRING_GROUPS: [(&str, &[(&str, &str)]); 10] = [
    ("GPU_NAME", s::gpu_name::ALL),
    ("GESTURE_MARK", s::gesture_mark::ALL),
    ("HOLD_MARK", s::hold_mark::ALL),
    ("KEY_MARK", s::key_mark::ALL),
    ("ENTER_MARK", s::enter_mark::ALL),
    ("SCROLL_MARK", s::scroll_mark::ALL),
    ("REVEAL_MARK", s::reveal_mark::ALL),
    ("CLEAR_MARK", s::clear_mark::ALL),
    ("GRIP_MARK", s::grip_mark::ALL),
    ("HELD_MARK", s::held_mark::ALL),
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
 * @property {Uint8Array} commits a live frame's own edits of the texts (`wb_abi::encode_commits`), for the editor core's `commit` untouched; empty when none
 * @property {number} commitMoves the timeline's move count the commits were described against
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
 * The page's viewport at a release: the core's `wb_abi::Seen`, as words.
 * @param {{ viewport: Box }} s
 * @returns {Uint8Array}
 */
export function encodeSeen(s) {
  const buf = new ArrayBuffer(SEEN_WORDS.WORDS * 4);
  const f = new Float32Array(buf);
  const b = s.viewport;
  f[SEEN_WORDS.VIEWPORT] = b.left;
  f[SEEN_WORDS.VIEWPORT + 1] = b.top;
  f[SEEN_WORDS.VIEWPORT + 2] = b.right;
  f[SEEN_WORDS.VIEWPORT + 3] = b.bottom;
  return new Uint8Array(buf);
}

/**
 * One package file to open.
 * @typedef {{ path: string, bytes: Uint8Array }} OpenDoc
 */

/**
 * The buffer `load_texts` reads: the core's `wb_abi::Open`. A string or bytes is a `u32` length then the content.
 * @param {{ program?: { name: string, text: string } | null, packages?: Array<{ label: string, files: OpenDoc[] }>, book?: OpenDoc[] }} open
 * @returns {Uint8Array}
 */
export function encodeOpen(open) {
  const enc = new TextEncoder();
  /** @type {Uint8Array[]} */
  const parts = [];
  const num = (/** @type {number} */ n) => { const b = new Uint8Array(4); new DataView(b.buffer).setUint32(0, n, true); parts.push(b); };
  const put = (/** @type {Uint8Array} */ b) => { num(b.length); parts.push(b); };
  parts.push(Uint8Array.of(open.program ? 1 : 0));
  if (open.program) { put(enc.encode(open.program.name)); put(enc.encode(open.program.text)); }
  const packages = open.packages ?? [];
  num(packages.length);
  for (const p of packages) {
    put(enc.encode(p.label));
    num(p.files.length);
    for (const f of p.files) { put(enc.encode(f.path)); put(f.bytes); }
  }
  const book = open.book ?? [];
  num(book.length);
  for (const f of book) { put(enc.encode(f.path)); put(f.bytes); }
  const out = new Uint8Array(parts.reduce((n, b) => n + b.length, 0));
  let at = 0;
  for (const b of parts) { out.set(b, at); at += b.length; }
  return out;
}

const utf8 = new TextDecoder();
/** A wire message's strings: bytes that are not UTF-8 refuse the message, as the core's decoder does. */
const wireUtf8 = new TextDecoder("utf-8", { fatal: true });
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
 * A reader of the messages the page decodes, which the core writes as `u32` words and length-prefixed UTF-8 strings.
 * @param {Uint8Array} bytes
 * @param {number} kind a `MESSAGE_KIND`
 * @param {string} what for the errors
 */
function wireReader(bytes, kind, what) {
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 0;
  const word = () => {
    if (at + 4 > bytes.length) throw new Error(`malformed ${what}: it ends early`);
    const v = dv.getUint32(at, true);
    at += 4;
    return v;
  };
  const str = () => {
    const n = word();
    if (at + n > bytes.length) throw new Error(`malformed ${what}: a string runs past the end`);
    let text;
    try {
      text = wireUtf8.decode(bytes.subarray(at, at + n));
    } catch {
      throw new Error(`malformed ${what}: a string is not UTF-8`);
    }
    at += n;
    return text;
  };
  if (word() !== VERSION) throw new Error(`${what} of another version, expected ${VERSION}`);
  if (word() !== kind) throw new Error(`not a ${what}`);
  return {
    word,
    str,
    /** a count of records of at least `min` bytes each: refused when the rest cannot hold them */
    count: (/** @type {number} */ min) => {
      const n = word();
      if (n * min > bytes.length - at) throw new Error(`malformed ${what}: a count runs past the end`);
      return n;
    },
    done: () => at === bytes.length,
    end: () => { if (at !== bytes.length) throw new Error(`malformed ${what}: bytes after its end`); },
  };
}

/**
 * An instance's key table (the core's `wb_abi::KeyTable`), as the bytes of a `KEYS` request.
 * @typedef {{ code: string, key: string, mods: number }} KeyEntry
 * @param {Uint8Array} bytes
 * @returns {KeyEntry[]}
 */
export function readKeyTable(bytes) {
  const r = wireReader(bytes, MESSAGE_KIND.KEYS, "key table");
  const n = r.count(12);
  /** @type {KeyEntry[]} */
  const out = [];
  for (let i = 0; i < n; i++) out.push({ code: r.str(), key: r.str(), mods: r.word() });
  r.end();
  return out;
}

/**
 * What a GPU program's draw means (the core's `wb_abi::GpuTable`), from the bytes of a `GPU_PROGRAM` request: the uniforms,
 * whose words come first in a draw, and the textures, whose texels follow them as words, in this order.
 * @typedef {{ name: string, ty: number, size: number, len: number }} GpuUniform
 * @typedef {{ name: string, format: number, width: number, height: number }} GpuTexture
 * @param {Uint8Array} bytes
 * @returns {{ uniforms: GpuUniform[], textures: GpuTexture[] }}
 */
export function readGpuTable(bytes) {
  const r = wireReader(bytes, MESSAGE_KIND.GPU_TABLE, "uniform table");
  const n = r.count(16);
  /** @type {GpuUniform[]} */
  const uniforms = [];
  let total = 0;
  for (let i = 0; i < n; i++) {
    const name = r.str(), ty = r.word(), size = r.word(), len = r.word();
    if (ty !== GPU_TYPE.F32 && ty !== GPU_TYPE.I32 && ty !== GPU_TYPE.U32) throw new Error(`malformed uniform table: type ${ty}`);
    if (size < 1 || size > 4) throw new Error(`malformed uniform table: size ${size}`);
    // a draw's uniform words are addressed in bytes by one u32 of the request record
    total += size * len;
    if (total > 0x3fffffff) throw new Error("malformed uniform table: too many words");
    uniforms.push({ name, ty, size, len });
  }
  /** @type {GpuTexture[]} */
  const textures = [];
  if (!r.done()) {
    // the rows are present only when there is one: a zero count would not encode back
    const t = r.count(16);
    if (t === 0) throw new Error("malformed uniform table: a zero texture count");
    for (let i = 0; i < t; i++) {
      const name = r.str(), format = r.word(), width = r.word(), height = r.word();
      if (uniforms.some((u) => u.name === name) || textures.some((x) => x.name === name)) throw new Error(`malformed uniform table: texture name ${name} is another row's`);
      if (format !== GPU_TEXTURE_FORMAT.RGBA8 && format !== GPU_TEXTURE_FORMAT.RGBA32F && format !== GPU_TEXTURE_FORMAT.RGBA32UI) throw new Error(`malformed uniform table: texture format ${format}`);
      if (name === GPU_NAME.ACCUMULATOR && format !== GPU_TEXTURE_FORMAT.RGBA32F) throw new Error("malformed uniform table: the accumulator is a float texture");
      if (width === 0 || height === 0 || width > 2048 || height > 2048) throw new Error(`malformed uniform table: texture size ${width} by ${height}`);
      // an RGBA8 texel is one word of a draw, the 16-byte formats four; the accumulator is the page's own and carries none
      if (name !== GPU_NAME.ACCUMULATOR) total += width * height * (format === GPU_TEXTURE_FORMAT.RGBA8 ? 1 : 4);
      if (total > 0x3fffffff) throw new Error("malformed uniform table: too many words");
      textures.push({ name, format, width, height });
    }
  }
  r.end();
  return { uniforms, textures };
}

/**
 * The page's answer to a GPU read or a program that did not build: the core's `wb_abi::GpuAnswer`, as bytes.
 * @typedef {object} GpuAnswerOf
 * @property {number} tag the read's tag, or the program's id for a compile failure
 * @property {number} kind a `GPU_ANSWER`
 * @property {number} [width] pixels, with `height` and `data`
 * @property {number} [height]
 * @property {Float32Array} [data] `width * height * 4` values
 * @property {string} [log] the failure's text
 * @param {GpuAnswerOf} a
 * @returns {Uint8Array}
 */
export function encodeGpuAnswer(a) {
  const pixels = a.kind === GPU_ANSWER.PIXELS;
  const log = pixels ? new Uint8Array(0) : new TextEncoder().encode(a.log ?? "");
  const data = pixels ? /** @type {Float32Array} */ (a.data) : new Float32Array(0);
  const words = pixels ? 7 : 5;
  const buf = new ArrayBuffer(words * 4 + (pixels ? data.length * 4 : log.length));
  const w = new Uint32Array(buf, 0, words);
  w[0] = VERSION;
  w[1] = MESSAGE_KIND.GPU_ANSWER;
  w[2] = a.tag;
  w[3] = a.kind;
  if (pixels) {
    w[4] = a.width ?? 0;
    w[5] = a.height ?? 0;
    w[6] = data.length;
    new Float32Array(buf, words * 4, data.length).set(data);
  } else {
    w[4] = log.length;
    new Uint8Array(buf, words * 4).set(log);
  }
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
    commits: blob.slice(g(HEADER.COMMITS_OFF), g(HEADER.COMMITS_OFF) + g(HEADER.COMMITS_LEN)), commitMoves: g(HEADER.COMMIT_MOVES),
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
    for (name, table) in STRING_GROUPS {
        let fields: Vec<String> = table.iter().map(|(n, v)| format!("{n}: {v:?}")).collect();
        let _ = writeln!(out, "export const {name} = Object.freeze({{ {} }});", fields.join(", "));
    }
    out.push_str(DECODER);
    out
}
