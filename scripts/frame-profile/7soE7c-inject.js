// @ts-nocheck
// Injected at document start (page world): times every rAF callback, every task over 4 ms seen by a heartbeat,
// and the main-thread time after the rAF callbacks of a frame until a posted message runs (style, layout, paint).
(() => {
  performance.setResourceTimingBufferSize?.(10000);
  const P = (window.__p = { raf: [], after: [], beats: [], start: performance.now(), marks: [] });
  const raf = window.requestAnimationFrame.bind(window);
  let pendingAfter = false;
  const ch = new MessageChannel();
  let lastEnd = 0;
  ch.port1.onmessage = () => { P.after.push([lastEnd, performance.now()]); pendingAfter = false; };
  window.requestAnimationFrame = (cb) => raf((ms) => {
    const a = performance.now();
    try { cb(ms); } finally {
      const b = performance.now();
      P.raf.push([a, b]);
      lastEnd = b;
      if (!pendingAfter) { pendingAfter = true; ch.port2.postMessage(0); }
    }
  });
  // heartbeat: a gap between 1 ms timeouts over 4 ms is main-thread time held by something
  let prev = performance.now();
  const beat = () => { const now = performance.now(); if (now - prev > 4) P.beats.push([prev, now]); prev = now; setTimeout(beat, 1); };
  setTimeout(beat, 1);
})();
