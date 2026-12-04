// The thin JS side of the wasm core: copies UTF-16 in, copies a frame out. It holds no decisions.
// A classic script; the page also sends its source text into the Worker, so it must stay
// self-contained (one function, no outside names).
function makeCoreDriver(inst) {
  const x = inst.exports;
  // Writes a string into wasm memory as UTF-16 units; returns [pointer, unit count].
  const put = (s) => {
    const n = s.length;
    if (n === 0) return [0, 0];
    const p = x.alloc(n * 2);
    const v = new Uint16Array(x.memory.buffer, p, n); // after alloc: memory may have grown
    for (let i = 0; i < n; i++) v[i] = s.charCodeAt(i);
    return [p, n];
  };
  // A call's frame, copied out of wasm memory (or the negative error code, or 0 for no frame).
  const out = (len) => (len <= 0 ? len : x.memory.buffer.slice(x.frame_ptr(), x.frame_ptr() + len));
  const withText = (s, f) => {
    const [p, n] = put(s);
    try { return f(p, n); } finally { if (n) x.dealloc(p, n * 2); }
  };
  return {
    setText: (s, now) => out(withText(s, (p, n) => x.set_text(p, n, now))),
    edit: (a, b, s, now) => out(withText(s, (p, n) => x.edit(a, b, p, n, now))),
    undo: (now) => out(x.undo(now)),
    redo: (now) => out(x.redo(now)),
    compose: (on, now) => out(x.compose(on ? 1 : 0, now)),
    tick: (now) => out(x.tick(now)),
    setWindow: (lo, hi) => out(x.set_window(lo, hi)),
    setPolicy: (p) => { x.set_policy(p); return 0; },
    // The core's whole text, for the page's sync check.
    text: () => {
      const n = x.text_units();
      return new TextDecoder("utf-16le").decode(new Uint16Array(x.memory.buffer.slice(x.frame_ptr(), x.frame_ptr() + n * 2)));
    },
  };
}

// Reads a frame (an ArrayBuffer) into plain fields; the arrays are views, not copies.
function readFrame(buf) {
  const w = new Uint32Array(buf);
  const f = {
    flags: w[1], len16: w[2], nlines: w[3], nspans: w[4], ndiags: w[5], blobLen: w[6], lo: w[7], hi: w[8],
    editStart: w[9], editDel: w[10], editIns: w[11], caret: w[12], undoDepth: w[13], redoDepth: w[14], bytes: w[15],
  };
  let at = 16;
  f.lineStarts = w.subarray(at, at + (f.hi - f.lo + 1)); at += f.hi - f.lo + 1;
  f.spans = w.subarray(at, at + f.nspans * 3); at += f.nspans * 3;
  f.diags = w.subarray(at, at + f.ndiags * 6); at += f.ndiags * 6;
  const insWords = (f.editIns + 1) >> 1;
  f.editText = f.editIns ? new TextDecoder("utf-16le").decode(new Uint16Array(buf, at * 4, f.editIns)) : "";
  at += insWords;
  f.blob = new Uint8Array(buf, at * 4, f.blobLen);
  f.stale = !!(f.flags & 1); f.hasEdit = !!(f.flags & 2); f.composing = !!(f.flags & 4);
  return f;
}
