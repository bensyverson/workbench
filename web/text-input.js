// The editor: a plain <textarea> for input (so IME, selection and accessibility are the
// browser's) over a layer that paints the highlight the core computed. The core owns the text,
// the undo history and the spans; this turns DOM events into (range, replacement) calls and
// paints the frames that come back.
//
// Per-key cost stays flat in the document's size: an edit is derived from the selection the
// browser reports, not from reading the whole text back; the highlight text comes from the
// frame (the visible window), never from the textarea.
import { SPAN_KIND, SENTINEL, hashUnits } from "./abi.js";

const LINE_HEIGHT = 20; // px; must match host.css
const MARGIN_LINES = 60; // lines painted above and below the visible ones
const VERIFY_AFTER_MS = 400; // idle time before the box's content is compared with the core's

/** @type {Record<number, string>} */
const CLASS_OF_KIND = {
  [SPAN_KIND.KEYWORD]: "k-kw",
  [SPAN_KIND.NUMBER]: "k-num",
  [SPAN_KIND.STRING]: "k-str",
  [SPAN_KIND.CHAR]: "k-chr",
  [SPAN_KIND.COMMENT]: "k-com",
  [SPAN_KIND.TYPE_NAME]: "k-type",
  [SPAN_KIND.FN_NAME]: "k-fn",
  [SPAN_KIND.DOC_COMMENT]: "k-doc",
};

/**
 * What the core will hold of a text: lines end in LF (a textarea's value already does, and a
 * file may not) and an unpaired surrogate is U+FFFD (as the core reads one), so the box and
 * the core start from, and stay at, the same characters.
 * @param {string} s
 */
export function normalizeText(s) {
  const lf = s.includes("\r") ? s.replace(/\r\n?/g, "\n") : s;
  return typeof lf.toWellFormed === "function" ? lf.toWellFormed() : lf.replace(/[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/g, "\ufffd");
}

const escapeHtml = (/** @type {string} */ s) => s.replace(/[&<>"]/g, (c) => (c === "&" ? "&amp;" : c === "<" ? "&lt;" : c === ">" ? "&gt;" : "&quot;"));

/**
 * The highlighted HTML of the window's text. Diagnostic ranges are underlined over the colors.
 * @param {import("./abi.js").Frame} f
 */
export function highlightHtml(f) {
  const text = f.windowText;
  const from = f.lineStarts[0];
  const to = from + text.length;
  /** @type {Array<[number, number, string]>} */
  const marks = [];
  for (let i = 0; i < f.diags.length; i += 6) {
    const s = f.diags[i], e = Math.max(f.diags[i + 1], s + 1);
    if (e <= from || s >= to) continue;
    const a = Math.max(s, from), b = Math.min(e, to);
    const last = marks[marks.length - 1];
    if (last && a <= last[1]) last[1] = Math.max(b, last[1]);
    else marks.push([a, b, f.str(f.diags[i + 4], f.diags[i + 5])]);
  }
  let out = "", j = 0;
  /** @param {number} a @param {number} b @param {string} cls */
  const emit = (a, b, cls) => {
    while (a < b) {
      while (j < marks.length && marks[j][1] <= a) j++;
      let end = b, mark = null;
      if (j < marks.length) {
        if (marks[j][0] <= a) { end = Math.min(b, marks[j][1]); mark = marks[j]; } else end = Math.min(b, marks[j][0]);
      }
      const piece = escapeHtml(text.slice(a - from, end - from));
      if (cls || mark) {
        const title = mark ? ` title="${escapeHtml(mark[2])}"` : "";
        out += `<span class="${cls}${mark ? " err" : ""}"${title}>${piece}</span>`;
      } else out += piece;
      a = end;
    }
  };
  let pos = from;
  for (let i = 0; i < f.spans.length; i += 3) {
    const s = Math.max(f.spans[i], from), e = Math.min(f.spans[i + 1], to);
    if (e <= s) continue;
    emit(pos, s, "");
    emit(s, e, CLASS_OF_KIND[f.spans[i + 2]] || "");
    pos = e;
  }
  emit(pos, to, "");
  return out + "\n";
}

/**
 * What the page asks of the core. Each answers when the core has applied it.
 * @typedef {object} EditorHooks
 * @property {(start: number, end: number, text: string, t0: number) => Promise<number>} edit resolves to the call's code (negative: refused)
 * @property {(text: string, caret: number, t0: number) => Promise<unknown>} replace the whole text, for what an edit cannot describe
 * @property {() => Promise<unknown>} undo
 * @property {() => Promise<unknown>} redo
 * @property {(on: boolean) => Promise<unknown>} compose
 * @property {(lo: number, hi: number) => Promise<unknown>} window
 * @property {() => boolean} idle no calls are in flight
 */

/**
 * @param {HTMLElement} host
 * @param {EditorHooks} hooks
 */
export function createEditor(host, hooks) {
  host.classList.add("wb-editor");
  host.innerHTML = '<pre class="wb-hl" aria-hidden="true"><code></code></pre><textarea class="wb-ta" spellcheck="false" autocapitalize="off" autocomplete="off" aria-label="Source"></textarea>';
  const layer = /** @type {HTMLElement} */ (host.querySelector("code"));
  const ta = /** @type {HTMLTextAreaElement} */ (host.querySelector("textarea"));
  const state = {
    composing: false,
    /** The selection as the last beforeinput saw it. */
    pre: { start: 0, end: 0, type: "", data: /** @type {string | null} */ (null) },
    lastLen: 0,
    /** The core's hash of its text, from the last frame. */
    lastHash: /** @type {number | undefined} */ (undefined),
    /** Undos and redos posted whose steps are not yet applied: the box's offsets are about to move. */
    stepping: 0,
    painted: { lo: 0, hi: 0, nlines: 0 },
    asking: false,
    /** The window last asked for, so an answer that does not cover the view cannot make the page ask forever. */
    asked: "",
    /** @type {ReturnType<typeof setTimeout> | undefined} */
    verifyTimer: undefined,
  };

  const place = () => {
    /** @type {HTMLElement} */ (layer.parentElement).style.transform = `translate(${-ta.scrollLeft}px, ${state.painted.lo * LINE_HEIGHT - ta.scrollTop}px)`;
  };

  /** Paints a frame's window and diagnostics. @param {import("./abi.js").Frame} f */
  function paint(f) {
    layer.innerHTML = highlightHtml(f);
    state.painted = { lo: f.winLo, hi: f.winHi, nlines: f.nlines };
    state.lastLen = f.textLen;
    state.lastHash = f.textHash;
    place();
    // The first paint of a frame whose window is not where the user is looking asks for the right one.
    refreshWindow();
  }

  const wanted = () => {
    const first = Math.floor(ta.scrollTop / LINE_HEIGHT);
    const visible = Math.ceil(ta.clientHeight / LINE_HEIGHT) || 40;
    return [Math.max(0, first - MARGIN_LINES), first + visible + MARGIN_LINES];
  };

  async function refreshWindow() {
    if (state.asking) return;
    const first = Math.floor(ta.scrollTop / LINE_HEIGHT);
    const visible = Math.ceil(ta.clientHeight / LINE_HEIGHT) || 40;
    const { lo, hi, nlines } = state.painted;
    const covered = (first >= lo + 5 || lo === 0) && (first + visible <= hi - 5 || hi >= nlines);
    if (covered) return;
    const [a, b] = wanted();
    if (state.asked === a + "," + b) return;
    state.asked = a + "," + b;
    state.asking = true;
    await hooks.window(a, b);
    state.asking = false;
    void refreshWindow();
  }
  ta.addEventListener("scroll", () => { place(); state.asked = ""; requestAnimationFrame(refreshWindow); });

  /** Replaces the document (a load): the box, the scroll and the caret start over. @param {string} text */
  function setText(text) {
    ta.value = normalizeText(text);
    ta.scrollTop = 0;
    ta.scrollLeft = 0;
    ta.setSelectionRange(0, 0);
    state.lastLen = ta.value.length;
    state.lastHash = undefined;
    state.painted = { lo: 0, hi: 0, nlines: 0 };
  }

  const scheduleVerify = () => {
    clearTimeout(state.verifyTimer);
    state.verifyTimer = setTimeout(verify, VERIFY_AFTER_MS);
  };

  /**
   * The box's whole text as the core will read it. A character the core would replace (an
   * unpaired surrogate) is replaced in the box too, keeping the selection.
   */
  function boxText() {
    const raw = ta.value;
    const text = normalizeText(raw);
    if (text !== raw) {
      const [a, b] = [ta.selectionStart, ta.selectionEnd];
      ta.value = text;
      ta.setSelectionRange(a, b);
    }
    return text;
  }

  /** Compares the box with the core's text (length, then a hash of the content) once the page is quiet, and heals a difference. */
  async function verify() {
    if (state.composing || state.stepping > 0) return; // compositionend and the step's reply schedule the check
    if (!hooks.idle()) return scheduleVerify();
    const text = boxText();
    if (text.length !== state.lastLen || (state.lastHash !== undefined && hashUnits(text) !== state.lastHash)) {
      await hooks.replace(text, ta.selectionEnd, performance.now());
    }
  }

  ta.addEventListener("beforeinput", (e) => {
    if (e.inputType === "historyUndo" || e.inputType === "historyRedo") {
      e.preventDefault();
      void step(e.inputType === "historyRedo");
      return;
    }
    // An edit now would be described against text the pending step is about to change.
    if (state.stepping > 0) {
      e.preventDefault();
      return;
    }
    state.pre = { start: ta.selectionStart, end: ta.selectionEnd, type: e.inputType, data: e.data };
  });

  ta.addEventListener("input", (e) => {
    // Absolute milliseconds, as the host's trace clock (timeOrigin + now) counts them.
    const t0 = performance.timeOrigin + (e.timeStamp > 0 && performance.now() - e.timeStamp < 2000 ? e.timeStamp : performance.now());
    const { start, end, type, data } = state.pre;
    const ev = /** @type {InputEvent} */ (e);
    const caret = ta.selectionStart;
    scheduleVerify();
    if (!ev.isComposing && !state.composing) {
      // Edits the selection describes: no read of the whole text.
      if ((type === "insertText" && data !== null) || type === "insertLineBreak" || type === "insertParagraph") {
        const text = type === "insertText" ? /** @type {string} */ (data) : "\n";
        if (ta.selectionEnd === start + text.length) { void send(start, end, text, t0); return; }
      } else if (/^delete(Content|Word|SoftLine|HardLine|ByCut)/.test(type) && start !== end) {
        void send(start, end, "", t0);
        return;
      } else if (/^delete\w*Backward$/.test(type) && start === end && caret <= start) {
        void send(caret, start, "", t0);
        return;
      }
    }
    // Anything else (a paste, a forward delete, an IME update): the core finds the change.
    void hooks.replace(boxText(), ta.selectionEnd, t0);
  });

  /** @param {number} start @param {number} end @param {string} text @param {number} t0 */
  async function send(start, end, text, t0) {
    const code = await hooks.edit(start, end, text, t0);
    if (code === -1) await hooks.replace(boxText(), ta.selectionEnd, t0);
  }

  /** Undo and redo are the core's; the box's own history is cancelled everywhere it could start. @param {boolean} redo */
  async function step(redo) {
    if (state.composing) return;
    state.stepping++;
    try {
      await (redo ? hooks.redo() : hooks.undo());
    } finally {
      state.stepping--;
      scheduleVerify();
    }
  }
  ta.addEventListener("keydown", (e) => {
    const k = e.key.toLowerCase();
    if ((e.metaKey || e.ctrlKey) && !e.altKey && (k === "z" || k === "y")) {
      e.preventDefault();
      void step(k === "y" || e.shiftKey);
    }
  });

  ta.addEventListener("compositionstart", () => { state.composing = true; void hooks.compose(true); });
  ta.addEventListener("compositionend", () => {
    // After the trailing input event, which some browsers send after compositionend.
    setTimeout(() => { state.composing = false; void hooks.compose(false); scheduleVerify(); }, 0);
  });

  /**
   * Applies an undo or redo step a frame carries to the box.
   * @param {import("./abi.js").Frame} f
   */
  function applyStep(f) {
    if (!f.hasEdit) return;
    ta.setRangeText(f.editText, f.editStart, f.editStart + f.editDel, "end");
    if (f.caret !== SENTINEL.NO_CARET) ta.setSelectionRange(f.caret, f.caret);
  }

  return {
    paint,
    setText,
    applyStep,
    /** Makes the box read-only: the core is gone for good, and what is in it is what the person can copy out. */
    freeze: () => { ta.readOnly = true; },
    /** The box's whole text: for a restart and for checks, never per key. */
    text: () => ta.value,
    focus: () => ta.focus(),
    /** @returns {{ length: number, selectionStart: number }} */
    box: () => ({ length: ta.value.length, selectionStart: ta.selectionStart }),
  };
}
