// The editor spike's page code. It holds no editing decisions: it turns DOM events into
// (range, replacement) calls, and paints the frames that come back. The core (wasm) owns the
// text, the undo history and the highlighting.
(() => {
  const $ = (id) => document.getElementById(id);
  const ta = $("ta"), hlin = $("hlin");
  const LH = 20; // line height in px; must match the CSS
  const MARGIN = 60; // lines painted above and below the visible ones
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const esc = (s) => s.replace(/[&<>]/g, (c) => (c === "&" ? "&amp;" : c === "<" ? "&lt;" : "&gt;"));
  const last = (a, n = 50) => a.slice(-n);
  const pct = (a, p) => (a.length ? a.slice().sort((x, y) => x - y)[Math.min(a.length - 1, Math.floor((a.length * p) / 100))] : NaN);
  const f2 = (n) => (Number.isFinite(n) ? n.toFixed(2) : "-");

  const st = {
    wasm: null, optics: "", large: "", core: null, mode: "worker", src: "optics", policy: 0, win: "vis",
    prev: "", version: 0, seq: 0, painted: null, lastFrame: null, composing: false, requestingWindow: false,
    keys: [], paste: null, undoRec: null, ime: { starts: 0, updates: 0, ends: 0, lastComposed: "" }, verifies: [], races: 0, load: null,
    auto: [], errors: [],
  };

  // ---- the core, in a Worker or inline -------------------------------------------------------
  const workerSource = () => `${makeCoreDriver.toString()}
let d = null;
onmessage = async (e) => {
  const m = e.data;
  try {
    if (m.op === "boot") { d = makeCoreDriver((await WebAssembly.instantiate(m.bytes, {})).instance); postMessage({ id: m.id }); return; }
    const t = performance.now();
    const r = d[m.op](...m.args);
    const ms = performance.now() - t;
    if (r instanceof ArrayBuffer) postMessage({ id: m.id, buf: r, ms }, [r]); else postMessage({ id: m.id, r, ms });
  } catch (err) { postMessage({ id: m.id, err: String(err && err.stack || err) }); }
};`;

  async function startCore(mode) {
    if (st.core) st.core.stop();
    if (mode === "worker") {
      const w = new Worker(URL.createObjectURL(new Blob([workerSource()], { type: "text/javascript" })));
      const waiting = new Map();
      let id = 0;
      w.onmessage = (e) => { const p = waiting.get(e.data.id); waiting.delete(e.data.id); e.data.err ? p.rej(new Error(e.data.err)) : p.res(e.data); };
      w.onerror = (e) => { st.errors.push("worker: " + (e.message || "error")); };
      const send = (msg, transfer) => new Promise((res, rej) => { const i = ++id; waiting.set(i, { res, rej }); w.postMessage({ ...msg, id: i }, transfer || []); });
      await send({ op: "boot", bytes: st.wasm.slice(0) });
      st.core = { stop: () => w.terminate(), call: (op, ...args) => send({ op, args }) };
    } else {
      const d = makeCoreDriver((await WebAssembly.instantiate(st.wasm, {})).instance);
      st.core = {
        stop() {},
        call: (op, ...args) => { const t = performance.now(); const r = d[op](...args); const ms = performance.now() - t; return Promise.resolve(r instanceof ArrayBuffer ? { buf: r, ms } : { r, ms }); },
      };
    }
    st.mode = mode;
  }

  // ---- painting ------------------------------------------------------------------------------
  const diagMessage = (f, i) => new TextDecoder().decode(f.blob.subarray(f.diags[i * 6 + 4], f.diags[i * 6 + 4] + f.diags[i * 6 + 5]));

  function html(text, from, f) {
    // Diagnostic ranges clipped to the window, merged into disjoint ranges.
    const to = from + text.length, dr = [];
    for (let i = 0; i < f.ndiags; i++) {
      const s = f.diags[i * 6], e = Math.max(f.diags[i * 6 + 1], s + 1);
      if (e <= from || s >= to) continue;
      const a = Math.max(s, from), b = Math.min(e, to);
      if (dr.length && a <= dr[dr.length - 1][1]) dr[dr.length - 1][1] = Math.max(b, dr[dr.length - 1][1]); else dr.push([a, b]);
    }
    let j = 0, out = "";
    const emit = (a, b, cls) => {
      while (a < b) {
        while (j < dr.length && dr[j][1] <= a) j++;
        let end = b, err = false;
        if (j < dr.length) { if (dr[j][0] <= a) { end = Math.min(b, dr[j][1]); err = true; } else end = Math.min(b, dr[j][0]); }
        const piece = esc(text.slice(a - from, end - from));
        out += cls || err ? `<span class="${cls ? "k" + cls : ""}${err ? " err" : ""}">${piece}</span>` : piece;
        a = end;
      }
    };
    let pos = from;
    for (let i = 0; i < f.nspans; i++) {
      const s = Math.max(f.spans[i * 3], from), e = Math.min(f.spans[i * 3 + 1], to);
      if (e <= s) continue;
      emit(pos, s, 0);
      emit(s, e, f.spans[i * 3 + 2]);
      pos = e;
    }
    emit(pos, to, 0);
    return out;
  }

  function place() { hlin.style.transform = `translate(${-ta.scrollLeft}px, ${(st.painted ? st.painted.lo : 0) * LH - ta.scrollTop}px)`; }

  // Paints a frame if the box still holds the text it was computed for.
  function paint(f, version) {
    if (version !== st.version) return false;
    const from = f.lineStarts[0], to = f.lineStarts[f.lineStarts.length - 1];
    hlin.innerHTML = html(ta.value.slice(from, to), from, f) + "\n";
    st.painted = { lo: f.lo, hi: f.hi };
    st.lastFrame = f;
    place();
    showDiags(f);
    return true;
  }

  const lineCol = (offset) => {
    const v = ta.value;
    let line = 1, at = 0, nl;
    while ((nl = v.indexOf("\n", at)) !== -1 && nl < offset) { line++; at = nl + 1; }
    return `${line}:${offset - at + 1}`;
  };
  function showDiags(f) {
    const n = Math.min(f.ndiags, 6);
    let h = f.ndiags ? `<b>${f.ndiags} diagnostics</b>${f.stale ? " (not reparsed yet)" : ""}<br>` : f.stale ? "not reparsed yet" : "no diagnostics";
    for (let i = 0; i < n; i++) h += `${lineCol(f.diags[i * 6])} E${String(f.diags[i * 6 + 2]).padStart(3, "0")} ${esc(diagMessage(f, i))}<br>`;
    $("diags").innerHTML = h;
  }

  function windowWanted() {
    if (st.win === "all") return [0, 0];
    const first = Math.floor(ta.scrollTop / LH), visible = Math.ceil(ta.clientHeight / LH);
    return [Math.max(0, first - MARGIN), first + visible + MARGIN];
  }
  async function refreshWindow() {
    if (st.win === "all" || st.requestingWindow || !st.painted) return;
    const first = Math.floor(ta.scrollTop / LH), visible = Math.ceil(ta.clientHeight / LH);
    const need = first < st.painted.lo + 5 && st.painted.lo > 0 || first + visible > st.painted.hi - 5;
    if (!need) return;
    st.requestingWindow = true;
    const v = st.version;
    const [lo, hi] = windowWanted();
    const r = await st.core.call("setWindow", lo, hi);
    st.requestingWindow = false;
    if (r.buf) paint(readFrame(r.buf), v);
    if (v === st.version) refreshWindow();
  }
  ta.addEventListener("scroll", () => { place(); requestAnimationFrame(refreshWindow); });

  // ---- loading ---------------------------------------------------------------------------------
  async function loadText(text) {
    st.version++;
    st.keys = []; st.paste = null; st.undoRec = null;
    ta.value = text; st.prev = text; ta.scrollTop = 0; ta.scrollLeft = 0; ta.setSelectionRange(0, 0);
    await st.core.call("setPolicy", st.policy);
    const t = performance.now();
    const [lo, hi] = st.win === "all" ? [0, 0] : [0, Math.ceil(ta.clientHeight / LH) + MARGIN];
    await st.core.call("setWindow", lo, hi);
    const r = await st.core.call("setText", text, performance.now());
    st.load = { chars: text.length, ms: performance.now() - t, wasmMs: r.ms };
    paint(readFrame(r.buf), st.version);
    status();
  }
  const sourceText = () => (st.src === "optics" ? st.optics : st.large);

  // ---- edits -----------------------------------------------------------------------------------
  // The change between two texts, as one UTF-16 range and replacement. The caret decides which
  // side of a repeated run the change sits on, so typing the same letter twice stays adjacent.
  function diff(a, b, caret) {
    const max = Math.min(a.length, b.length);
    let pre = 0;
    while (pre < max && a.charCodeAt(pre) === b.charCodeAt(pre)) pre++;
    let suf = 0;
    const smax = max - pre;
    while (suf < smax && a.charCodeAt(a.length - 1 - suf) === b.charCodeAt(b.length - 1 - suf)) suf++;
    suf = Math.max(0, Math.min(suf, b.length - caret));
    pre = Math.min(pre, max - suf);
    const isHigh = (c) => c >= 0xd800 && c < 0xdc00, isLow = (c) => c >= 0xdc00 && c < 0xe000;
    if (pre > 0 && isHigh(a.charCodeAt(pre - 1))) pre--;
    if (suf > 0 && isLow(a.charCodeAt(a.length - suf))) suf--;
    return { start: pre, end: a.length - suf, text: b.slice(pre, b.length - suf) };
  }

  const record = (kind, rec) => {
    if (kind === "key" || kind === "ime") { st.keys.push(rec); if (st.keys.length > 200) st.keys.shift(); }
    else if (kind === "paste") st.paste = rec;
    else st.undoRec = rec;
    schedule();
  };
  const afterPaint = (cb) => requestAnimationFrame(() => setTimeout(cb, 0));

  let inflight = Promise.resolve();
  function onInput(e) {
    const t0 = e.timeStamp > 0 && performance.now() - e.timeStamp < 2000 && e.timeStamp <= performance.now() ? e.timeStamp : performance.now();
    const cur = ta.value, d = diff(st.prev, cur, ta.selectionEnd);
    const wasComposing = e.isComposing || st.composing;
    if (wasComposing) st.ime.updates++;
    st.prev = cur;
    const version = ++st.version, tSend = performance.now();
    const kind = /Paste|Drop/.test(e.inputType || "") || d.text.length > 400 ? "paste" : wasComposing ? "ime" : "key";
    const run = async () => {
      const tCall = performance.now();
      const r = await st.core.call("edit", d.start, d.end, d.text, tSend);
      const tReply = performance.now();
      if (typeof r.buf === "undefined") { st.errors.push("edit refused: " + r.r); await resync(); return; }
      const f = readFrame(r.buf);
      const painted = paint(f, version);
      const tDom = performance.now();
      if (painted) {
        const rec = { total: tDom - t0, diff: tSend - t0, queue: tCall - tSend, wasm: r.ms, trip: tReply - tCall, paint: tDom - tReply, frameBytes: r.buf.byteLength, spans: f.nspans, chars: d.text.length, stale: f.stale };
        afterPaint(() => { rec.nextFrame = performance.now() - t0; });
        record(kind, rec);
      }
      status(f);
    };
    inflight = inflight.then(run).catch((err) => { st.errors.push(String(err && err.stack || err)); });
  }
  ta.addEventListener("input", onInput);

  async function resync() {
    const [lo, hi] = windowWanted();
    await st.core.call("setWindow", lo, hi);
    const r = await st.core.call("setText", ta.value, performance.now());
    st.prev = ta.value;
    paint(readFrame(r.buf), st.version);
  }

  // Undo and redo are the core's. The box's own history is cancelled everywhere it could start.
  async function step(redo, t0 = performance.now()) {
    if (st.composing) return;
    const v = ++st.version;
    const r = await st.core.call(redo ? "redo" : "undo", performance.now());
    if (!r.buf) { st.version = v; return; } // nothing to do
    const f = readFrame(r.buf);
    if (ta.value !== st.prev) { st.races++; return; }
    if (f.hasEdit) {
      ta.setRangeText(f.editText, f.editStart, f.editStart + f.editDel, "end");
      ta.setSelectionRange(f.caret, f.caret);
      st.prev = ta.value;
      const line = ta.value.slice(0, f.caret).split("\n").length - 1;
      if (line * LH < ta.scrollTop || (line + 1) * LH > ta.scrollTop + ta.clientHeight) ta.scrollTop = Math.max(0, line * LH - ta.clientHeight / 2);
    }
    paint(f, v);
    const tDom = performance.now();
    const rec = { total: tDom - t0, wasm: r.ms, chars: f.editIns + f.editDel };
    afterPaint(() => { rec.nextFrame = performance.now() - t0; });
    record("undo", rec);
    status(f);
    verify("after " + (redo ? "redo" : "undo"));
  }
  ta.addEventListener("beforeinput", (e) => {
    if (e.inputType === "historyUndo" || e.inputType === "historyRedo") { e.preventDefault(); step(e.inputType === "historyRedo"); }
  });
  ta.addEventListener("keydown", (e) => {
    const k = e.key.toLowerCase();
    if ((e.metaKey || e.ctrlKey) && !e.altKey && (k === "z" || k === "y")) {
      e.preventDefault();
      step(k === "y" || e.shiftKey);
    }
  });

  // ---- IME -------------------------------------------------------------------------------------
  ta.addEventListener("compositionstart", () => { st.composing = true; st.ime.starts++; inflight = inflight.then(() => st.core.call("compose", 1, performance.now())); });
  ta.addEventListener("compositionend", (e) => {
    st.ime.ends++; st.ime.lastComposed = e.data || "";
    // After the trailing input event, which some browsers send after compositionend.
    setTimeout(() => { st.composing = false; inflight = inflight.then(async () => { const r = await st.core.call("compose", 0, performance.now()); if (r.buf) { const f = readFrame(r.buf); paint(f, st.version); status(f); } verify("after composition"); }); }, 0);
  });

  // Reparse deferred while typing runs here once the core says it is quiet.
  setInterval(async () => {
    if (!st.core || st.composing) return;
    const v = st.version, r = await st.core.call("tick", performance.now());
    if (r.buf) { const f = readFrame(r.buf); paint(f, v); status(f); }
  }, 100);

  // ---- checks ----------------------------------------------------------------------------------
  async function verify(why) {
    await inflight;
    const core = (await st.core.call("text")).r, box = ta.value;
    let at = -1;
    if (core !== box) { at = 0; const m = Math.min(core.length, box.length); while (at < m && core.charCodeAt(at) === box.charCodeAt(at)) at++; }
    const rec = { why, ok: core === box, coreChars: core.length, boxChars: box.length, firstDifference: at };
    st.verifies.push(rec); if (st.verifies.length > 30) st.verifies.shift();
    $("auto").innerHTML = `Text check (${esc(why)}): <b class="${rec.ok ? "ok" : "bad"}">${rec.ok ? "core and box match" : "MISMATCH at " + at}</b> (${core.length} vs ${box.length} UTF-16 units).`;
    schedule();
    return rec;
  }
  $("verify").onclick = () => verify("button");

  const caretAtMiddle = () => {
    const v = ta.value, mid = v.length >> 1;
    const at = v.indexOf("\n\n", mid);
    const pos = at === -1 ? mid : at + 2;
    ta.focus(); ta.setSelectionRange(pos, pos);
    const line = v.slice(0, pos).split("\n").length - 1;
    ta.scrollTop = Math.max(0, line * LH - ta.clientHeight / 2);
    return pos;
  };
  async function type50() {
    caretAtMiddle();
    await new Promise((r) => requestAnimationFrame(() => setTimeout(r, 50)));
    st.keys = [];
    for (let i = 0; i < 50; i++) {
      const p = ta.selectionEnd, ch = "abcdefghij"[i % 10];
      ta.setRangeText(ch, p, p, "end");
      ta.dispatchEvent(new InputEvent("input", { inputType: "insertText", data: ch, bubbles: true }));
      await inflight;
      await sleep(25);
    }
  }
  const bigPaste = () => {
    const unit = st.large.replace(/^bench 1\n/, "");
    let s = "";
    while (s.length < 1_000_000) s += unit;
    return s.slice(0, s.lastIndexOf("\n\n", 1_000_000) + 2);
  };
  async function paste1MB() {
    const text = bigPaste();
    caretAtMiddle();
    await sleep(50);
    const p = ta.selectionStart, t0 = performance.now();
    ta.setRangeText(text, p, p, "end");
    const setMs = performance.now() - t0; // the browser's own cost to put 1 MB in the box; not in "total"
    ta.dispatchEvent(new InputEvent("input", { inputType: "insertFromPaste", data: null, bubbles: true }));
    await inflight;
    if (st.paste) st.paste.boxSetMs = setMs;
    return st.paste;
  }
  $("type50").onclick = type50;
  $("paste").onclick = paste1MB;
  $("clip").onclick = async () => {
    try { await navigator.clipboard.writeText(bigPaste()); $("auto").textContent = "1 MB of Bench text is on the clipboard. Click in the editor and paste."; }
    catch (e) { $("auto").textContent = "The browser refused clipboard access (" + e.message + "). Use 'Paste 1 MB at the caret' instead, or copy text from another file."; }
  };

  const summary = () => {
    const k = last(st.keys);
    const col = (name) => k.map((r) => r[name]).filter((x) => x !== undefined);
    return {
      keys: k.length,
      keyToDom: { median: pct(col("total"), 50), p95: pct(col("total"), 95), max: Math.max(...col("total"), 0) },
      nextFrame: { median: pct(col("nextFrame"), 50), p95: pct(col("nextFrame"), 95) },
      wasmCall: { median: pct(col("wasm"), 50), p95: pct(col("wasm"), 95) },
      workerTrip: { median: pct(col("trip"), 50), p95: pct(col("trip"), 95) },
      decodeAndPaint: { median: pct(col("paint"), 50), p95: pct(col("paint"), 95) },
      frameBytes: pct(col("frameBytes"), 50),
    };
  };

  async function runAll() {
    const combos = [
      ["optics", "worker", 0, "vis"], ["optics", "main", 0, "vis"], ["large", "worker", 0, "vis"], ["large", "main", 0, "vis"],
      ["large", "worker", 0, "all"], ["large", "worker", 2, "vis"],
    ];
    st.auto = [];
    for (const [src, mode, policy, win] of combos) {
      $("auto").textContent = `Running ${src} / ${mode} / reparse ${policy} / spans ${win}…`;
      st.src = src; st.policy = policy; st.win = win;
      $("src").value = src; $("mode").value = mode; $("policy").value = String(policy); $("win").value = win;
      await startCore(mode);
      await loadText(sourceText());
      await type50();
      await sleep(300);
      const s = summary();
      const p = await paste1MB();
      await sleep(300);
      const ok1 = await verify("auto: after paste");
      const t0 = performance.now();
      await step(false, t0);
      const u = st.undoRec;
      st.auto.push({ config: { src, mode, policy, win }, load: st.load, keys: s, paste: p && { total: p.total, wasm: p.wasm, trip: p.trip, paint: p.paint, nextFrame: p.nextFrame, frameBytes: p.frameBytes, spans: p.spans }, undoOfPaste: u && { total: u.total, wasm: u.wasm }, textMatchesAfterPaste: ok1.ok });
      schedule();
    }
    $("auto").innerHTML = "<b>Automatic checks done.</b> See the results block.";
    st.src = "optics"; st.policy = 0; st.win = "vis"; $("src").value = "optics"; $("policy").value = "0"; $("win").value = "vis";
    await loadText(sourceText());
  }
  $("runall").onclick = runAll;

  // ---- readout ---------------------------------------------------------------------------------
  let timer = 0;
  function schedule() { if (!timer) timer = setTimeout(() => { timer = 0; render(); }, 250); }
  function status(f) {
    f = f || st.lastFrame;
    $("status").innerHTML = `Core: ${st.mode === "worker" ? "Worker (blob URL)" : "main thread"}, ${st.wasm ? Math.round(st.wasm.byteLength / 1024) : "?"} KB wasm. Text: ${ta.value.length} UTF-16 units${f ? `, ${f.nlines} lines. <b>Undo groups: ${f.undoDepth}</b>, redo: ${f.redoDepth}` : ""}. IME: ${st.ime.starts} compositions, ${st.ime.updates} updates, ${st.ime.ends} ended. ${st.load ? `Loaded in ${f2(st.load.ms)} ms.` : ""}`;
  }
  function render() {
    const s = summary();
    const row = (label, o) => `<tr><td>${label}</td><td class="n">${f2(o.median)}</td><td class="n">${f2(o.p95)}</td></tr>`;
    let h = `<tr><th>Last ${s.keys} keys (ms)</th><th>Median</th><th>p95</th></tr>` + row("Input event to highlight DOM updated", s.keyToDom) + row("Next frame painted", s.nextFrame) + row("wasm call (apply + reparse + spans + frame)", s.wasmCall) + (st.mode === "worker" ? row("Worker round trip (post to reply)", s.workerTrip) : "") + row("Decode frame + paint DOM", s.decodeAndPaint);
    if (st.paste) h += `<tr><th>Last paste (${st.paste.chars} chars)</th><th colspan="2">ms</th></tr><tr><td>Input event to highlight DOM updated</td><td class="n" colspan="2">${f2(st.paste.total)}</td></tr><tr><td>wasm call</td><td class="n" colspan="2">${f2(st.paste.wasm)}</td></tr>`;
    if (st.undoRec) h += `<tr><th>Last undo or redo</th><th colspan="2">ms</th></tr><tr><td>Request to highlight DOM updated</td><td class="n" colspan="2">${f2(st.undoRec.total)}</td></tr>`;
    $("timing").innerHTML = h;
    $("copy").textContent = JSON.stringify({
      where: location.protocol, ua: navigator.userAgent, config: { src: st.src, mode: st.mode, policy: st.policy, win: st.win },
      keys: s, paste: st.paste, undoOrRedo: st.undoRec, ime: st.ime, undoGroups: st.lastFrame && st.lastFrame.undoDepth, load: st.load,
      textChecks: st.verifies, raceSkips: st.races, errors: st.errors, auto: st.auto,
    }, null, 1);
    status();
  }
  $("copyres").onclick = async () => {
    render();
    const text = $("copy").textContent;
    try { await navigator.clipboard.writeText(text); $("copied").textContent = "Copied."; }
    catch { const r = document.createRange(); r.selectNodeContents($("copy")); const sel = getSelection(); sel.removeAllRanges(); sel.addRange(r); $("copied").textContent = "Selected; press Cmd/Ctrl+C."; }
  };

  // ---- controls and boot -----------------------------------------------------------------------
  $("src").onchange = async () => { st.src = $("src").value; await loadText(sourceText()); };
  $("mode").onchange = async () => { await startCore($("mode").value); await loadText(ta.value); };
  $("policy").onchange = async () => { st.policy = +$("policy").value; await st.core.call("setPolicy", st.policy); };
  $("win").onchange = async () => { st.win = $("win").value; const [lo, hi] = windowWanted(); const r = await st.core.call("setWindow", lo, hi); paint(readFrame(r.buf), st.version); };

  async function fetchOrAsk(name, kind) {
    try { const r = await fetch(name); if (!r.ok) throw new Error(r.status); return kind === "bytes" ? await r.arrayBuffer() : await r.text(); }
    catch (e) {
      $("status").innerHTML = `Could not fetch ${name} (${esc(String(e.message || e))}), probably because this page is a local file. Choose it here: <input type="file" id="pick">`;
      return new Promise((res) => { $("pick").onchange = async (ev) => { const f = ev.target.files[0]; res(kind === "bytes" ? await f.arrayBuffer() : await f.text()); }; });
    }
  }
  (async () => {
    try {
      st.wasm = await fetchOrAsk("editor.wasm", "bytes");
      st.optics = await fetchOrAsk("optics.bench", "text");
      st.large = generateLarge(st.optics, 10000);
      await startCore("worker");
      await loadText(st.optics);
      render();
    } catch (e) { $("status").innerHTML = `<b class="bad">Failed to start:</b> ${esc(String(e && e.stack || e))}`; }
  })();
})();
