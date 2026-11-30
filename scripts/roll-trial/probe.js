// @ts-nocheck -- injected into a browser page by hand; it reaches into two recorded hand-ins' own elements.
// A hand probe for a roll leg's page: README.md, "Probing a leg's page". sleepy has no drag or scroll
// verb, so a command is JSON filled into #xcmd and the result is logged to the console.
// The pointer events made here are synthetic (isTrusted false) and cannot test pointer capture.
(() => {
  let held = null;
  const deepAt = (x, y) => {
    let n = document.elementFromPoint(x, y);
    while (n && n.shadowRoot) {
      const m = n.shadowRoot.elementFromPoint(x, y);
      if (!m || m === n) break;
      n = m;
    }
    return n;
  };
  const all = (root, out = []) => {
    for (const n of root.querySelectorAll("*")) {
      out.push(n);
      if (n.shadowRoot) all(n.shadowRoot, out);
    }
    return out;
  };
  const fire = (type, x, y, target) =>
    target.dispatchEvent(new PointerEvent(type, { bubbles: true, composed: true, cancelable: true, pointerId: 1, button: 0, buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y }));
  const ops = {
    down: (c) => { held = deepAt(c.x, c.y); fire("pointerdown", c.x, c.y, held); return held.tagName + "." + held.getAttribute("class"); },
    move: (c) => { fire("pointermove", c.x, c.y, held); return "moved"; },
    up: (c) => { fire("pointerup", c.x, c.y, held); held = null; return "up"; },
    escape: () => { window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })); return "escape"; },
    // What a click at a point would reach.
    at: (c) => { const n = deepAt(c.x, c.y); return n.tagName + " " + (n.getAttribute("wb-control") || n.getAttribute("class") || "") + " " + (n.getAttribute("wb-value") || ""); },
    // Sets scrollLeft (when given) on every box that scrolls sideways, and reports them.
    scroll: (c) => all(document)
      .filter((n) => n.scrollWidth > n.clientWidth + 5 && /auto|scroll/.test(getComputedStyle(n).overflowX))
      .map((n) => {
        if (c.x !== undefined) n.scrollLeft = c.x;
        return { cls: String(n.className), left: n.scrollLeft, width: n.scrollWidth, view: n.clientWidth };
      }),
    // Does a click at the center of each element that sends the "cell" Control reach one? A note's bar
    // is the one drawn with a pointer cursor (the Haiku hand-in's markup).
    covered: () => {
      const out = { cells: 0, cellsCovered: 0, bars: 0, barsCovered: 0, offscreen: 0 };
      for (const n of all(document).filter((e) => e.getAttribute("wb-control") === "cell")) {
        const r = n.getBoundingClientRect();
        const hit = deepAt(r.x + r.width / 2, r.y + r.height / 2);
        if (!hit) { out.offscreen++; continue; }
        const bar = n.style.cursor === "pointer";
        out[bar ? "bars" : "cells"]++;
        if (hit.getAttribute("wb-control") !== "cell") out[bar ? "barsCovered" : "cellsCovered"]++;
      }
      return out;
    },
    // The notes: the Sonnet element's state as [pitch, start, length], or the Haiku view's range inputs.
    notes: () => {
      const grid = all(document).find((n) => n.tagName === "PIANOROLL-GRID");
      if (grid) return { playhead: grid._state.playhead, notes: grid._state.notes.map((n) => [n.pitch, n.start, n.length]) };
      return all(document)
        .filter((n) => n.tagName === "INPUT" && n.type === "range" && n.hasAttribute("wb-control"))
        .map((n) => ({ id: JSON.parse(n.getAttribute("wb-value")).index, length: n.value, max: n.max }));
    },
  };
  addEventListener("DOMContentLoaded", () => {
    const box = document.createElement("input");
    box.id = "xcmd";
    box.style.cssText = "position:fixed;right:0;bottom:0;width:4px;height:4px;opacity:0";
    document.body.appendChild(box);
    box.addEventListener("input", (e) => {
      e.stopPropagation();
      const command = JSON.parse(box.value);
      console.log("XCMD " + box.value + " -> " + JSON.stringify(ops[command.op](command)));
    });
  });
})();
