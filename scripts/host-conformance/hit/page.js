// The page the hit test runs in: the page `wb bundle` writes for a fixture, with one script added after the page's own. The script
// waits for the page to settle, brings the fixture's pane to the front, finds the svg the fixture drew, and asks the browser's
// `document.elementFromPoint` at each sample point (a point in CSS pixels from the svg's top left, divided by `unit` into the
// svg's own units and mapped to the page by its `getScreenCTM`, so a framed view's viewBox is honored). The answer for a point is
// the nearest control at or above the element the browser found, by its `title` (scene.js gives each control one; the core's
// `names` reads it back as a label), `none` where the element is in the pane and no control is above it, or `outside:<tag>` for
// an element that is not in the pane: a layer of the page's own, or a planted one. The page's own files are not touched.
// The script is a real function, type-checked here and sent as its source text, so it uses nothing outside itself.

/**
 * @typedef {{ x: number, y: number }} Point
 * @typedef {{
 *   ua: string,
 *   dpr: number,
 *   viewport: { width: number, height: number },
 *   found: boolean,
 *   box: { left: number, top: number, width: number, height: number },
 *   settledMs: number,
 *   answers: Record<string, string>,
 * }} Seen what the script writes into `#result`
 * @typedef {{ pane: string, points: readonly Point[], deadlineMs: number, quietMs: number, plant: boolean, rootSelector: string, unit: number }} ProbeOptions
 */

/**
 * Runs after the page's script.
 * @param {ProbeOptions} o
 */
async function tail(o) {
  const out = /** @type {HTMLElement} */ (document.getElementById("result"));
  const t0 = performance.now();
  let lastMutation = t0;
  new MutationObserver(() => { lastMutation = performance.now(); }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
  const sleep = (/** @type {number} */ ms) => new Promise((r) => setTimeout(r, ms));
  const status = () => (document.querySelector(".wb-status-text")?.textContent ?? "").trim();
  const booted = () => status() !== "" && status() !== "checking..." && document.querySelector(".wb-app") !== null;
  const waitFor = async (/** @type {() => boolean} */ ready) => {
    while (performance.now() - t0 < o.deadlineMs) {
      if (ready() && performance.now() - lastMutation >= o.quietMs) return true;
      await sleep(25);
    }
    return false;
  };

  const write = (/** @type {object} */ rest) => {
    out.textContent = JSON.stringify({ ua: navigator.userAgent, dpr: window.devicePixelRatio, viewport: { width: window.innerWidth, height: window.innerHeight }, settledMs: Math.round(performance.now() - t0), ...rest });
    out.setAttribute("data-done", "ok");
  };
  const empty = { left: 0, top: 0, width: 0, height: 0 };

  if (!(await waitFor(booted))) return write({ found: false, box: empty, answers: {} });
  const tab = /** @type {HTMLElement | null} */ (document.querySelector(`[role=tab][title="${o.pane}"]`));
  if (tab && tab.getAttribute("aria-selected") !== "true") {
    tab.click();
    await sleep(50);
    await waitFor(() => true);
  }
  const body = tab?.closest(".wb-tile")?.querySelector(".wb-body > .wb-pane:not([hidden])") ?? null;
  const svg = /** @type {SVGSVGElement | null} */ (body?.querySelector(o.rootSelector) ?? null);
  if (!body || !svg) return write({ found: false, box: empty, answers: {} });
  svg.scrollIntoView({ block: "start", inline: "start" });
  await sleep(50);
  const r = svg.getBoundingClientRect();
  const box = { left: r.left, top: r.top, width: r.width, height: r.height };
  // the svg's own units to the page's pixels (its viewBox, if it has one: a framed view's units are the frame's)
  const ctm = svg.getScreenCTM();
  if (!ctm) return write({ found: false, box, answers: {} });

  if (o.plant) {
    // a layer of the page's own over part of the fixture, as a stylesheet or an overlay would put one: 160 by 60 px, 100 px in
    const layer = document.createElement("div");
    layer.className = "planted-layer";
    layer.style.cssText = `position:fixed;left:${box.left + 100}px;top:${box.top + 100}px;width:160px;height:60px;background:rgba(255,0,0,0.08);z-index:2147483647`;
    document.body.appendChild(layer);
  }

  /** @type {Record<string, string>} */
  const answers = {};
  for (const p of o.points) {
    const at = new DOMPoint(p.x / o.unit, p.y / o.unit).matrixTransform(ctm);
    const el = document.elementFromPoint(at.x, at.y);
    let answer = el ? `outside:${el.localName}${el.classList.contains("planted-layer") ? ".plant" : ""}` : "outside:null";
    if (el && body.contains(el)) answer = "none";
    for (let n = el; n && body.contains(n); n = n.parentElement) {
      const title = n.getAttribute("title") ?? "";
      if (/^e\d+$/.test(title)) { answer = title; break; }
    }
    answers[`${p.x},${p.y}`] = answer;
  }
  write({ found: true, box, answers });
}

/**
 * The page with the script in it: a `<pre id="result">` and the script before `</body>` (or at the end).
 * @param {string} html a `wb bundle` page
 * @param {ProbeOptions} options
 * @returns {string}
 */
export function instrument(html, options) {
  const bodyEnd = html.toLowerCase().lastIndexOf("</body>");
  const at = bodyEnd < 0 ? html.length : bodyEnd;
  const script = `<pre id="result">probing</pre><script>(${tail.toString()})(${JSON.stringify(options)});</script>`;
  return `${html.slice(0, at)}${script}${html.slice(at)}`;
}

/** @param {string} text @returns {Seen} */
export function parseSeen(text) {
  return JSON.parse(text);
}
