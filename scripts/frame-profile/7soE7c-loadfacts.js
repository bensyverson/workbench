// @ts-nocheck
const nav = performance.getEntriesByType("navigation")[0];
const res = performance.getEntriesByType("resource");
const byType = {};
for (const r of res) {
  const ext = (r.name.split("?")[0].match(/\.(\w+)$/) || [, "other"])[1];
  const k = r.initiatorType + ":" + ext;
  byType[k] = (byType[k] || 0) + 1;
}
const kitJs = res.filter((r) => /\/kit\/.*\.(m?js)(\?|$)/.test(r.name)).length;
const pkg = res.filter((r) => /\/examples\//.test(r.name)).length;
const lastRes = Math.max(...res.map((r) => r.responseEnd));
const P = window.__p;
const rafs = P.raf;
const firstRaf = rafs.length ? rafs[0][0] : null;
const long = P.beats.filter(([a, b]) => b - a > 20).map(([a, b]) => [Math.round(a), Math.round(b - a)]);
const busy = P.beats.reduce((s, [a, b]) => s + (b - a), 0);
const views = document.querySelectorAll("canvas, svg").length;
const st = (xs) => { const d = xs.map(([a, b]) => b - a).sort((x, y) => x - y); if (!d.length) return null; const sum = d.reduce((s, x) => s + x, 0); return { n: d.length, mean: +(sum / d.length).toFixed(2), p50: +d[d.length >> 1].toFixed(1), p95: +d[Math.floor(d.length * 0.95)].toFixed(1), max: +d[d.length - 1].toFixed(1), sum: Math.round(sum) }; };
const fetches = res.filter((r) => r.initiatorType === "fetch" || r.initiatorType === "other").map((r) => r.name.replace(location.origin, "")).slice(0, 5);
const lastMod = Math.round(Math.max(...res.filter((r) => /\.m?js/.test(r.name)).map((r) => r.responseEnd)));
return { rafStats: st(rafs.slice(1)), firstRafDur: rafs[0] && +(rafs[0][1]-rafs[0][0]).toFixed(1), afterStats: st(P.after.slice(1)), fetches, lastModuleResponseEnd: lastMod,
  status: document.body.innerText.slice(0, 200).replace(/\s+/g, " "),
  domContentLoaded: Math.round(nav.domContentLoadedEventEnd),
  loadEvent: Math.round(nav.loadEventEnd),
  resources: res.length, kitJs, pkg, byType, lastResponseEnd: Math.round(lastRes),
  rafCount: rafs.length, firstRaf: firstRaf && Math.round(firstRaf),
  heldOver50: long, heartbeatHeldTotal: Math.round(busy), now: Math.round(performance.now()),
  canvasOrSvg: views,
};
