// @ts-nocheck
const args = { sel, n, values, index: typeof index === "undefined" ? 0 : index, change: typeof change === "undefined" ? false : change, settle: typeof settle === "undefined" ? 50 : settle }; // args: — set a control n times and time each: the event handler, then the frames until quiet.
const P = window.__p;
const els = [...document.querySelectorAll(args.sel)];
if (!els.length) return { error: "no element for " + args.sel, ranges: [...document.querySelectorAll("input")].slice(0, 30).map((e) => e.type + ":" + (e.name || e.id || e.getAttribute("aria-label") || e.closest("label")?.innerText?.slice(0, 20))) };
const el = els[args.index ?? 0];
const frame = () => new Promise((r) => requestAnimationFrame(() => r()));
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const orig = el.value;
const out = [];
for (let k = 0; k < args.n; k++) {
  await wait(150);
  const r0 = P.raf.length, a0 = P.after.length;
  const t0 = performance.now();
  el.value = args.values[0] === "@append" ? orig + (k % 2 ? "" : " ") : String(args.values[k % args.values.length]);
  el.dispatchEvent(new Event("input", { bubbles: true }));
  if (args.change) el.dispatchEvent(new Event("change", { bubbles: true }));
  const t1 = performance.now();
  for (let f = 0; f < 4; f++) await frame();
  await wait(args.settle ?? 50);
  const rafs = P.raf.slice(r0).filter(([a]) => a >= t0);
  const afters = P.after.slice(a0).filter(([a]) => a >= t0);
  const rafMs = rafs.reduce((s, [a, b]) => s + b - a, 0);
  const afterMs = afters.reduce((s, [a, b]) => s + b - a, 0);
  const busyEnd = Math.max(t1, ...rafs.filter(([a, b]) => b - a >= 1).map(([, b]) => b), ...afters.filter(([a, b]) => b - a >= 1).map(([, b]) => b));
  const beats = P.beats.filter(([a, b]) => a >= t0 - 1 && b - a > 8).map(([a, b]) => [Math.round(a - t0), Math.round(b - a)]);
  const timeline = rafs.filter(([a, b]) => b - a >= 0.5).map(([a, b]) => ["raf", Math.round(a - t0), +(b - a).toFixed(1)]).concat(afters.filter(([a, b]) => b - a >= 0.5).map(([a, b]) => ["after", Math.round(a - t0), +(b - a).toFixed(1)]));
  out.push({ beats, timeline, handler: +(t1 - t0).toFixed(1), rafJs: +rafMs.toFixed(1), afterRaf: +afterMs.toFixed(1), maxRaf: +Math.max(0, ...rafs.map(([a, b]) => b - a)).toFixed(1), latency: +(busyEnd - t0).toFixed(1) });
}
const med = (k) => { const v = out.map((o) => o[k]).sort((x, y) => x - y); return v[v.length >> 1]; };
return { n: out.length, median: { handler: med("handler"), rafJs: med("rafJs"), afterRaf: med("afterRaf"), latency: med("latency") }, each: out };
