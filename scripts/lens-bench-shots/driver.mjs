// Capture harness, never part of the product: injected into a scratch copy of a bundled page by build.mjs. It polls
// `cmd.json` beside the page (sleepy's --file-root lets a file: page fetch it) and runs each new command's `code`
// as an async function body with the helpers `H`. The result lands in #lbs-status as "<id> <json>".
(() => {
  const status = document.createElement("div");
  status.id = "lbs-status";
  status.style.cssText = "position:fixed;left:0;bottom:0;width:1px;height:1px;overflow:hidden;opacity:0.01;z-index:99999";
  document.documentElement.appendChild(status);
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const q = (sel) => document.querySelector(sel);
  const qa = (sel) => [...document.querySelectorAll(sel)];
  const center = (el) => {
    const b = el.getBoundingClientRect();
    return [b.left + b.width / 2, b.top + b.height / 2];
  };
  const fire = (el, type, x, y, extra = {}) =>
    el.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, pointerId: 7, pointerType: "mouse", isPrimary: true, button: 0, buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y, ...extra }));
  /** A person's drag: press on `el`, move by (dx, dy) in steps, release. Returns the handle's box before and after. */
  const drag = async (el, dx, dy, steps = 12) => {
    const [x, y] = center(el);
    fire(el, "pointerdown", x, y);
    for (let i = 1; i <= steps; i++) {
      fire(el, "pointermove", x + (dx * i) / steps, y + (dy * i) / steps);
      await sleep(30);
    }
    fire(el, "pointerup", x + dx, y + dy);
    await sleep(600);
  };
  /** Text of the first match, or null. */
  const text = (sel) => q(sel)?.textContent ?? null;
  /** Sets an input's or select's value as a person's edit would: the native setter, then input and change. */
  const set = (el, v) => {
    const proto = el.tagName === "SELECT" ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(proto, "value").set.call(el, String(v));
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  };
  /** The text of the pane whose text starts with `title` (Readouts, Focus, Catalog ...). */
  const pane = (title) => qa(".wb-pane").map((p) => p.textContent).find((x) => x.startsWith(title)) ?? null;
  /** Clicks the tab with this label. */
  const tab = (label) => qa(".wb-tab").find((t) => t.textContent === label)?.click();
  /** The editor's text from the first `.surface(` for `n` characters. */
  const program = (n = 400) => {
    const s = q(".wb-pane-editor").textContent;
    const i = s.indexOf(".surface(");
    return s.slice(i, i + n);
  };
  const ctl = (label) => q(`[aria-label="${label}"]`);
  const H = { sleep, q, qa, center, fire, drag, text, set, pane, tab, program, ctl };
  const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
  let last = 0;
  const tick = async () => {
    try {
      const c = await (await fetch(`cmd.json?${Date.now()}`)).json();
      if (c.id > last) {
        last = c.id;
        let out;
        try {
          out = await new AsyncFunction("H", c.code)(H);
        } catch (e) {
          out = `ERR ${e && e.message ? e.message : e}`;
        }
        status.textContent = `${c.id} ${JSON.stringify(out) ?? "null"}`;
      }
    } catch {
      // no command yet
    }
    setTimeout(tick, 200);
  };
  tick();
})();
