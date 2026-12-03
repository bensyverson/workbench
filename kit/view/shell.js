// The kit's one shell element for render views, <wb-view>. A layer on the view protocol, not a second mechanism: the
// host mounts it as it mounts a package's own element, sets `snapshot`, and listens for the same four events. What it
// adds is everything a view's author would otherwise write by hand and get wrong:
//
//   - it calls the view's pure `render(snapshot)` and updates the page in place (patch.js), so focus, a caret, typed
//     text and a drag survive snapshots arriving on every frame;
//   - it applies the frame rule (land.js), so geometry is written once in frame units and labels and handles stay in
//     CSS pixels, upright where a stack mirrors the view;
//   - it turns the gestures the markup declares (gestures.js) into wb-grip, wb-control, wb-param and wb-edit, with the
//     pointer captured on itself (never on a handle, which the next snapshot may replace) and converted to the frame.
//     A `wb-drag`'s sends are drag.js's: here it is only told where the pointer is and what is under it. What a click
//     sends, given where its press began, is press.js's. Whether a release cancels, being outside the view, is
//     release.js's.
//
// It decides nothing and keeps no state a run could depend on. A render that throws, or markup that is not well
// formed or cannot land, is thrown from the `snapshot` setter, where the host lists it once (H015) and shows the
// part's text. Only a page imports this file; everything it uses is tested in Node.

import { parseMarkup } from "./markup.js";
import { gestureOf, gripDetail, sendDetail, bindDetail, inputValue, clampInput, framePoint, isNativeInput, normalizeAttrs, SEND_ATTRS } from "./gestures.js";
import { land, isBox } from "./land.js";
import { patch } from "./patch.js";
import { createDragger, targetUnder } from "./drag.js";
import { createPresses, clickFor } from "./press.js";
import { releasedOutside, createSliderDrag } from "./release.js";
import { SHELL_TAG } from "./tag.js";
import { PAPER_STYLE } from "./paper.js";

/** The shell's own style: the view's paper, a framed view's strokes stay in pixels, and what is marked wb-at reads upright under a mirrored stack. */
const STYLE = `
${PAPER_STYLE}
${SHELL_TAG} { display: block; }
${SHELL_TAG} svg[wb-layer="frame"] * { vector-effect: non-scaling-stroke; }
${SHELL_TAG} .wb-upright { transform: scale(var(--wb-flip-x, 1), var(--wb-flip-y, 1)); }
${SHELL_TAG} [wb-grip] { cursor: grab; touch-action: none; }
${SHELL_TAG} [wb-drag] { cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; -webkit-user-drag: none; }
${SHELL_TAG}[wb-dragging], ${SHELL_TAG}[wb-dragging] * { cursor: grabbing; user-select: none; -webkit-user-select: none; }
${SHELL_TAG} [wb-control]:not(input, select, textarea), ${SHELL_TAG} [wb-param]:not(input, select, textarea), ${SHELL_TAG} [wb-edit]:not(input, select, textarea) { cursor: pointer; }
`;
const SENDERS = SEND_ATTRS.map((a) => `[${a}]`).join(",");

/** An element's gestures, read from its attributes as the check reads the markup's. @param {Element} el */
const readAt = (el) => gestureOf({ tag: el.localName, attrs: Object.fromEntries(el.getAttributeNames().map((k) => [k, el.getAttribute(k) ?? ""])), children: [] });
/** @param {Element} el */
const gestureAt = (el) => readAt(el).gesture;

function defineShell() {
  class ViewShell extends HTMLElement {
    /** @type {((snapshot: any) => unknown) | null} */
    #render = null;
    /** @type {any} */
    #snapshot = null;
    /** What the page was last patched to: the markup and the extent it landed in. @type {string | null} */
    #shown = null;
    /** The drag in flight: its Grip, its pointer, where it was pressed and the last frame point sent. @type {{ grip: { grip: string, index: number }, pointer: number, from: { x: number, y: number }, at: number[] } | null} */
    #drag = null;
    /** The native input a person is moving: from its first input event to its change, or to their letting go of it with none. @type {Element | null} */
    #live = null;
    #wired = false;
    /** @type {((ev: KeyboardEvent) => void) | null} */
    #onKey = null;
    /** @type {((ev: Event) => void) | null} */
    #onRelease = null;
    /** @type {((ev: Event) => void) | null} */
    #onPress = null;
    #sliders = createSliderDrag({ outside: (from, to) => this.#outside(from, to), later: (fn) => { setTimeout(fn); } });
    /** The record fields of the part's record Controls, which the host sets. @type {Record<string, import("./drag.js").RecordSchema>} */
    #records = {};
    /** The pointer of the record drag held, and how to stop listening for it. @type {{ pointer: number, done: () => void } | null} */
    #held = null;
    #presses = createPresses();
    #dragger = createDragger({
      send: (detail) => this.#send("wb-control", detail),
      schema: (control) => this.#records[control],
      overs: () => [...this.querySelectorAll("[wb-over]")].flatMap((el) => { const over = readAt(el).over; return over ? [over.value] : []; }),
      target: (x, y, drag) => targetUnder(this.ownerDocument.elementsFromPoint(x, y), this, drag, this.#records[drag.control])?.value ?? null,
      point: (x, y) => this.#point(x, y),
      extent: () => (isBox(this.#snapshot?.frame?.extent) ? this.#snapshot.frame.extent : null),
      later: (fn) => { requestAnimationFrame(fn); },
    });

    /** The host sets the fields of each record Control once, before the first drag. */
    set records(records) { this.#records = records ?? {}; }
    get records() { return this.#records; }
    /** The run moved under a drag (a scrub, a new text): it is cancelled, so a Program hears that no commit follows. */
    drop() { this.#dragger.cancel(); this.#unhold(); }

    /** The view's pure render function: the host sets it once, from the view's module. */
    set render(fn) { this.#render = typeof fn === "function" ? fn : null; this.#shown = null; this.#draw(); }
    get render() { return this.#render; }
    set snapshot(snapshot) { this.#snapshot = snapshot; this.#draw(); }
    get snapshot() { return this.#snapshot; }

    connectedCallback() {
      const root = this.ownerDocument;
      if (!root.getElementById("wb-view-style")) root.head.appendChild(Object.assign(root.createElement("style"), { id: "wb-view-style", textContent: STYLE }));
      // Escape drops a drag in flight; the key goes to whatever has focus, so it is heard on the document
      this.#onKey = (/** @type {KeyboardEvent} */ ev) => {
        if (ev.key !== "Escape") return;
        if (this.#drag) this.#end("cancel", false);
        if (this.#held) { this.#dragger.cancel(ev.timeStamp); this.#unhold(); }
      };
      root.addEventListener("keydown", this.#onKey);
      // a pointer let go ends what it was moving, wherever it is by then: a range dragged out and back to where it
      // began fires no change, and would stay the person's, never the snapshot's, for good
      this.#onRelease = (/** @type {any} */ ev) => {
        if (this.#sliders.heldByOther(ev)) return;
        if (ev.type === "pointercancel") this.#sliders.cancel(ev);
        const putBack = ev.type === "pointerup" ? this.#sliders.up(ev) : null;
        if (!putBack) { this.#left(this.#live); return; }
        this.#live = null;
        this.#sendBound(putBack, "preview", ev.timeStamp);
        this.#settle();
      };
      root.addEventListener("pointerup", this.#onRelease, true);
      root.addEventListener("pointercancel", this.#onRelease, true);
      // a slider still held at a new press of its pointer's type lost its release, and a later one is not its own. Heard
      // in the capture phase, before the view takes the press
      this.#onPress = (/** @type {any} */ ev) => { if (ev.isPrimary !== false) this.#sliders.again(ev); };
      root.addEventListener("pointerdown", this.#onPress, true);
      if (this.#wired) return;
      this.#wired = true;
      this.addEventListener("pointerdown", (ev) => this.#down(ev));
      this.addEventListener("pointermove", (ev) => this.#move(ev, "preview"));
      this.addEventListener("pointerup", (ev) => this.#move(ev, "commit"));
      this.addEventListener("pointercancel", (ev) => { if (ev.isPrimary) this.#presses.cancel(); this.#move(ev, "cancel"); });
      this.addEventListener("lostpointercapture", (ev) => {
        this.#move(ev, "cancel");
        // only the view's own: a touch's first capture is the handle's, and it is lost as the drag takes the pointer
        if (ev.target === this && this.#held?.pointer === ev.pointerId) { this.#dragger.cancel(ev.timeStamp); this.#unhold(); }
      });
      // a link or an image in a handle is dragged by the kit, not by the browser
      this.addEventListener("dragstart", (ev) => { if (this.#held) ev.preventDefault(); });
      this.addEventListener("click", (ev) => this.#click(ev));
      this.addEventListener("input", (ev) => this.#bound(ev, "preview"));
      this.addEventListener("change", (ev) => this.#bound(ev, "commit"));
      // a control a person has left shows the snapshot's value again, even when no new snapshot follows
      // (and one left with no change at all, a text typed and put back, is no longer being moved)
      this.addEventListener("focusout", (ev) => { this.#left(ev.target); this.#settle(); });
    }

    disconnectedCallback() {
      if (this.#drag) this.#end("cancel", false);
      this.drop();
      if (this.#onKey) this.ownerDocument.removeEventListener("keydown", this.#onKey);
      this.#onKey = null;
      if (this.#onRelease) for (const type of ["pointerup", "pointercancel"]) this.ownerDocument.removeEventListener(type, this.#onRelease, true);
      this.#onRelease = null;
      if (this.#onPress) this.ownerDocument.removeEventListener("pointerdown", this.#onPress, true);
      this.#onPress = null;
    }

    #draw() {
      const snapshot = this.#snapshot;
      if (!snapshot || !this.#render) return;
      const text = this.#render(snapshot);
      if (typeof text !== "string") throw new Error(`its render returned ${text === null ? "null" : typeof text}, not a string of markup`);
      const extent = snapshot.frame?.extent ?? null;
      const shown = `${JSON.stringify(extent)}\n${text}`;
      if (shown === this.#shown) return;
      const parsed = parseMarkup(text);
      if (!parsed.ok) throw new Error(`its markup is not well formed at line ${parsed.line}, column ${parsed.column}: ${parsed.message}`);
      // a gesture attribute under its one name (lower case), so the selectors below find it on an SVG element too
      const landed = land(normalizeAttrs(parsed.nodes), extent);
      if (landed.problems.length) throw new Error(`its markup cannot land in its frame: ${landed.problems[0].message} (${landed.problems[0].fix})`);
      const active = this.ownerDocument.activeElement;
      patch(this, landed.nodes, { doc: this.ownerDocument, keep: (el) => el === this.#live || el === active });
      this.#shown = shown;
    }

    /** A person let go of the control they were moving, with no `change` to say so: it shows the snapshot's value again. @param {EventTarget | null} el */
    #left(el) {
      if (!el || el !== this.#live) return;
      this.#live = null;
      this.#settle();
    }

    /** Patches again shortly, once the control a person left is no longer theirs. */
    #settle() {
      // two frames on: the snapshot that answers a commit is set at the end of the next frame, and patching to the
      // one before it would show the old value for a frame
      requestAnimationFrame(() => requestAnimationFrame(() => {
        this.#shown = null;
        // a throw here has no caller to list it: the next snapshot's draw throws it to the host
        try { this.#draw(); } catch { this.#shown = null; }
      }));
    }

    /** A client point in the view's frame, or null when the view has no frame with a box. @param {number} x @param {number} y */
    #point(x, y) {
      const extent = this.#snapshot?.frame?.extent;
      if (!isBox(extent)) return null;
      const style = getComputedStyle(this);
      const flip = ["--wb-flip-x", "--wb-flip-y"].map((v) => style.getPropertyValue(v).trim() === "-1");
      return framePoint(this.getBoundingClientRect(), extent, flip, x, y);
    }

    /** @param {string} type @param {unknown} detail */
    #send(type, detail) { this.dispatchEvent(new CustomEvent(type, { detail, bubbles: true })); }

    /** @param {PointerEvent} ev */
    #down(ev) {
      this.#dragger.reset();
      if (ev.isPrimary !== false) this.#sliders.down(ev.target, ev);
      if (ev.button === 0 && ev.isPrimary) { const { el, send } = this.#sender(ev.target); this.#presses.down(el, send); }
      const handle = ev.target instanceof Element ? ev.target.closest("[wb-grip], [wb-drag]") : null;
      if (!handle || !this.contains(handle) || this.#drag || this.#held || ev.button !== 0) return;
      const { gesture: g, drag } = readAt(handle);
      if (drag) { this.#press(ev, drag); return; }
      if (!g || g.kind !== "grip") return;
      const grip = (this.#snapshot?.grips ?? []).find((/** @type {any} */ x) => x.id === g.grip && x.index === g.index);
      const at = this.#point(ev.clientX, ev.clientY);
      if (!grip || grip.disabled || !at) return;
      ev.preventDefault();
      // captured here, not on the handle: each preview returns as a snapshot, and a handle it replaced would drop the drag
      // (a pointer that is not active, a synthetic one, cannot be captured: the drag then lasts while it stays over the view)
      try { this.setPointerCapture(ev.pointerId); } catch { /* not an active pointer */ }
      this.#drag = { grip: { grip: g.grip, index: g.index }, pointer: ev.pointerId, from: { x: ev.clientX, y: ev.clientY }, at };
      this.#send("wb-grip", gripDetail(this.#drag.grip, at, "preview", ev.altKey));
    }

    /**
     * A press on a record drag's handle. The pointer is heard on the document until it is let go, and is captured on
     * the view only once the drag begins, so a press and release in place is still the handle's click.
     * @param {PointerEvent} ev @param {import("./gestures.js").DragGesture} drag
     */
    #press(ev, drag) {
      // a native input inside a handle keeps its own pointer
      const input = /** @type {Element} */ (ev.target).closest("input, select, textarea");
      if (input && this.contains(input)) return;
      const at = (/** @type {PointerEvent} */ e) => ({ x: e.clientX, y: e.clientY, time: e.timeStamp });
      if (!this.#dragger.press(drag, at(ev))) return;
      ev.preventDefault();
      const root = this.ownerDocument;
      /** @type {Array<[string, (e: any) => void]>} */
      const listeners = [
        ["pointermove", (e) => {
          if (e.pointerId !== ev.pointerId || !this.#dragger.move(at(e))) return;
          // (a synthetic pointer cannot be captured)
          try { this.setPointerCapture(e.pointerId); } catch { /* not an active pointer */ }
          this.setAttribute("wb-dragging", "");
        }],
        ["pointerup", (e) => {
          if (e.pointerId !== ev.pointerId) return;
          if (this.#outside(at(ev), at(e))) this.#dragger.cancel(e.timeStamp); else this.#dragger.release(at(e));
          this.#unhold();
        }],
        ["pointercancel", (e) => { if (e.pointerId === ev.pointerId) { this.#dragger.cancel(e.timeStamp); this.#unhold(); } }],
      ];
      for (const [type, fn] of listeners) root.addEventListener(type, fn);
      // this pointer pressing again says its release never came (a menu or a dialog took it). Heard in the capture
      // phase, which this press has already passed, and before the new press reaches any view
      const again = (/** @type {PointerEvent} */ e) => { if (e.pointerId === ev.pointerId) { this.#dragger.cancel(e.timeStamp); this.#unhold(); } };
      root.addEventListener("pointerdown", again, true);
      this.#held = { pointer: ev.pointerId, done: () => { for (const [type, fn] of listeners) root.removeEventListener(type, fn); root.removeEventListener("pointerdown", again, true); } };
    }

    /** Lets go of the record drag's pointer. */
    #unhold() {
      const held = this.#held;
      if (!held) return;
      this.#held = null;
      held.done();
      this.removeAttribute("wb-dragging");
      if (this.hasPointerCapture(held.pointer)) this.releasePointerCapture(held.pointer);
    }

    /** Whether a release cancels the drag pressed at `from` (release.js). @param {{ x: number, y: number }} from @param {{ x: number, y: number }} to */
    #outside(from, to) { return releasedOutside(this, from, to, !isBox(this.#snapshot?.frame?.extent)); }

    /** @param {PointerEvent} ev @param {"preview" | "commit" | "cancel"} type  what the event says; a release outside the view is a cancel */
    #move(ev, type) {
      const drag = this.#drag;
      if (!drag || ev.pointerId !== drag.pointer) return;
      const phase = type === "commit" && this.#outside(drag.from, { x: ev.clientX, y: ev.clientY }) ? "cancel" : type;
      if (phase !== "cancel") drag.at = this.#point(ev.clientX, ev.clientY) ?? drag.at;
      if (phase === "preview") this.#send("wb-grip", gripDetail(drag.grip, drag.at, phase, ev.altKey)); else this.#end(phase, phase === "commit" && ev.altKey);
    }

    /** Ends the drag in flight: its commit at the last point, or its cancel. @param {"commit" | "cancel"} phase @param {boolean} alt */
    #end(phase, alt) {
      const drag = this.#drag;
      if (!drag) return;
      this.#drag = null;
      if (this.hasPointerCapture(drag.pointer)) this.releasePointerCapture(drag.pointer);
      this.#send("wb-grip", gripDetail(drag.grip, drag.at, phase, alt));
    }

    /** The sending element at or around `target`, or null. @param {EventTarget | null} target */
    #around(target) {
      const el = target instanceof Element ? target.closest(SENDERS) : null;
      return el && this.contains(el) && !isNativeInput(el.localName) ? el : null;
    }

    /** What a click on `target` is for (press.js), and what that element sends now. @param {EventTarget | null} target */
    #sender(target) {
      const found = clickFor(target, this.#around(target), (control) => this.#around(control) === control);
      const g = found.el ? gestureAt(found.el) : null;
      return { ...found, send: g?.kind === "send" ? g : null };
    }

    /** @param {MouseEvent} ev */
    #click(ev) {
      // no click follows a drag that began
      if (this.#dragger.swallows(ev.detail)) return;
      const { el, send, control, cancel } = this.#sender(ev.target);
      if (cancel) ev.preventDefault();
      // a bound checkbox's or radio's words change it, and its own `change` says so
      const bound = !!control && (control.type === "checkbox" || control.type === "radio") && readAt(control).gesture?.kind === "bind";
      const g = this.#presses.click(el, send, ev.detail, ev.target, control && { control, bound });
      if (g) this.#send(g.event, sendDetail(g, ev.timeStamp));
    }

    /** @param {Event} ev @param {"preview" | "commit"} phase */
    #bound(ev, phase) {
      const el = ev.target;
      if (!(el instanceof Element) || !isNativeInput(el.localName) || this.#sliders.drops(el)) return;
      if (!this.#sendBound(el, phase, ev.timeStamp)) return;
      this.#live = phase === "preview" ? el : null;
      if (phase === "commit") this.#settle();
    }

    /** Sends a bound input's value; false when the element is not bound. @param {Element} el @param {"preview" | "commit"} phase @param {number} time */
    #sendBound(el, phase, time) {
      const g = gestureAt(el);
      if (g?.kind !== "bind") return false;
      // held to the input's own min and max: the host refuses a number outside the Control's range, it never clamps
      this.#send(g.event, bindDetail(g, clampInput(inputValue(/** @type {any} */ (el)), /** @type {any} */ (el)), phase, time));
      return true;
    }
  }
  customElements.define(SHELL_TAG, ViewShell);
}

if (typeof customElements !== "undefined" && !customElements.get(SHELL_TAG)) defineShell();
