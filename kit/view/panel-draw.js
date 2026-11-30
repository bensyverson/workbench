// What a page draws of a solved panel (kit/panel/README.md, "What a page must do with a solved box"), as data: each
// element, its style, and what it does. No DOM: panel-patch.js puts it on the page. Every size and place here is the
// solver's; the browser is asked to measure nothing.

import { EDGES } from "../panel/props.js";
import { LINE } from "../panel/measure.js";
import { gestureOfSend, rangeAttrs, targetOf } from "./panel-gesture.js";

/** @import { Box, ColorName, Line, Props } from "../panel/panel.js" */
/** @typedef {import("./judge.js").Sender} Sender */
/**
 * What an element does when pressed or moved: `press` sends once; `bind` is a slider's; `off` sends nothing and lets
 * nothing around it send; `tab` shows a child of the tabs box `id`. `scroll` is a box whose `thumb` child follows its
 * scrolling.
 * @typedef {{ press?: Sender, bind?: Sender, off?: true, tab?: { id: string, index: number }, scroll?: { h: number, content: number }, thumb?: true }} Meta
 */
/**
 * One element. `key` is its identity among its siblings, which keeps it (its scroll, a drag) from one drawing to the
 * next; `css` its whole inline style; `value` a range input's value.
 * @typedef {{ key: string, tag: "div" | "span" | "button" | "input", css: string, attrs: Record<string, string>, text?: string, value?: string, meta?: Meta, children: Item[] }} Item
 */
/** @typedef {Record<string, string | number | undefined>} Style */

const color = (/** @type {ColorName} */ name) => `var(--panel-${name})`;
const px = (/** @type {number} */ n) => `${n}px`;
/** @param {Style} style */
const css = (style) => Object.entries(style).filter(([, v]) => v !== undefined).map(([k, v]) => `${k}:${v}`).join(";");

const BAR_WIDE = 3;
/** A scroll bar's thumb in a box `h` high over `content`. @param {number} h @param {number} content */
export const thumbHeight = (h, content) => Math.max(4, (h * h) / content);

/** A box's place in the element around it, whose own place is `at`. @param {{ x: number, y: number, w: number, h: number }} r @param {{ x: number, y: number }} at @returns {Style} */
const placed = (r, at) => ({ position: "absolute", left: px(r.x - at.x), top: px(r.y - at.y), width: px(r.w), height: px(r.h) });

/** Edges drawn inside the box, so a line takes no room. @param {Props["line"]} line */
function edges(line) {
  const drawn = line === true ? EDGES : [line].flat().filter((e) => e !== undefined);
  const shadow = { top: "inset 0 1px 0 0", right: "inset -1px 0 0 0", bottom: "inset 0 -1px 0 0", left: "inset 1px 0 0 0" };
  return drawn.length ? drawn.map((e) => `${shadow[/** @type {keyof typeof shadow} */ (e)]} ${color("hair")}`).join(",") : undefined;
}

/** One element for each line of text, at its own place. @param {Line[]} lines @param {{ x: number, y: number }} at @param {string} [name] @returns {Item[]} */
const spans = (lines, at, name = "line") => lines.map((l, i) => ({
  key: `${name}#${i}`, tag: "span", attrs: {}, text: l.text, children: [],
  css: css({ position: "absolute", left: px(l.x - at.x), top: px(l.y - at.y), height: px(LINE) }),
}));

/**
 * Each child's identity among its siblings: its key, else its column in a gridRow, else its place among the unkeyed
 * ones of its type, so what of another type appears above it does not take its elements. A slider's holds what it sends to as well: one that now sends
 * elsewhere is another element, and a drag in flight never moves to a new target. The other fields of a Control's
 * record are left out (but a keyed Control's `key`), since they may change as the run plays.
 * @param {Box[]} children @returns {string[]}
 */
function identities(children) {
  /** @type {Record<string, number>} */
  const seen = {};
  return children.map((c) => {
    const place = () => (c.col === undefined ? `#${(seen[c.type] = (seen[c.type] ?? -1) + 1)}` : `@${c.col}`);
    const own = c.props.key === undefined ? `${c.type}${place()}` : `${c.type}:${JSON.stringify(c.props.key)}`;
    const send = /** @type {Record<string, any> | undefined} */ (c.props.send);
    if (c.type !== "slider" || !send) return own;
    const { kind, name } = targetOf(send);
    return `${own}>${JSON.stringify([kind, name, send.field ?? null, send.value?.key ?? null])}`;
  });
}

/** The parts of a box that are not its children: its text, its bar, its tab labels. @param {Box} box @param {Item} item */
function inside(box, item) {
  const { props } = box;
  const { min = 0, max = 1, value = 0 } = props;
  if (box.lines) item.children.push(...spans(box.lines, box));
  if (box.type === "slider") {
    item.tag = "input";
    item.value = String(value);
    item.attrs = { ...rangeAttrs({ min, max, step: props.step }), ...(props.disabled ? { disabled: "" } : {}) };
  } else if (box.type === "meter") {
    const part = max > min ? Math.min(1, Math.max(0, (value - min) / (max - min))) : 0;
    const bar = (/** @type {string} */ key, /** @type {Style} */ style) => ({ key, tag: /** @type {const} */ ("div"), attrs: {}, children: [], css: css({ position: "absolute", left: "0px", ...style }) });
    item.children.push(
      bar("outline", { top: "2px", width: px(box.w), height: px(Math.max(0, box.h - 4)), "box-shadow": `inset 0 0 0 1px ${color("dim")}` }),
      bar("fill", { top: "3px", width: px(box.w * part), height: px(Math.max(0, box.h - 6)), background: color(props.tone ?? "dim") }),
    );
  }
}

/**
 * @param {Box} box @param {{ x: number, y: number }} at  the place of the element around it
 * @param {{ key: string, id: string, scrolls: boolean, tabs: Map<string, number>, headerTop?: number, flow?: Style }} o
 *   `id` names the box from the root by identities; `scrolls` whether a box around it scrolls
 * @returns {Item}
 */
function draw(box, at, o) {
  const { props, type } = box;
  const disabled = !!props.disabled;
  /** @type {Style} */
  const style = placed(box, at);
  if (type === "text") Object.assign(style, { color: color(props.color ?? "ink"), "font-weight": props.bold ? 700 : undefined });
  if (props.background) style.background = color(props.background);
  style["box-shadow"] = edges(props.line);
  if (type === "button") {
    style.background = disabled ? color("shade") : undefined;
    style["box-shadow"] = `inset 0 0 0 1px ${color(disabled ? "hair" : props.tone ?? "dim")}`;
    style.color = color(disabled ? "dim" : props.tone ?? "ink");
  }
  if (type === "slider") style["accent-color"] = color("accent");
  if (props.scroll) Object.assign(style, { "overflow-x": "hidden", "overflow-y": "auto" });
  // a header row is in its grid's flow, which is what `sticky` takes: it stays at the top while the grid is in view
  if (o.flow) Object.assign(style, { position: "sticky", left: undefined, ...o.flow, background: color(props.background ?? "paper"), "z-index": 1 });

  /** @type {Item} */
  const item = { key: o.key, tag: type === "button" ? "button" : "div", css: "", attrs: type === "button" ? { type: "button", ...(disabled ? { disabled: "" } : {}) } : {}, children: [] };
  /** @type {Meta} */
  const meta = {};
  if (disabled) meta.off = true;
  else if (props.send) {
    const range = type === "slider" ? { min: props.min ?? 0, max: props.max ?? 0, ...(props.step === undefined ? {} : { step: props.step }) } : undefined;
    const gesture = gestureOfSend({ send: props.send, range });
    if (gesture.kind === "bind") meta.bind = gesture; else { meta.press = gesture; style.cursor = "pointer"; }
  }
  const content = box.content ?? 0;
  const overfull = !!props.scroll && content > box.h + 0.01;
  if (overfull) meta.scroll = { h: box.h, content };
  if (Object.keys(meta).length) item.meta = meta;
  item.css = css(style);
  inside(box, item);

  const names = identities(box.children);
  const scrolls = o.scrolls || !!props.scroll;
  const child = (/** @type {Box} */ c, /** @type {number} */ i, /** @type {Partial<Parameters<typeof draw>[2]>} */ more = {}) =>
    draw(c, box, { key: names[i], id: `${o.id}/${names[i]}`, scrolls, tabs: o.tabs, ...more });

  if (type === "tabs") {
    const chosen = o.tabs.get(o.id) ?? 0;
    const shown = chosen < box.children.length ? chosen : 0;
    (box.strip ?? []).forEach((tab, i) => {
      const on = i === shown;
      item.children.push({
        key: `tab#${i}`, tag: "button", attrs: { type: "button", role: "tab", "aria-selected": String(on) }, meta: { tab: { id: o.id, index: i } },
        css: css({ ...placed(tab, box), cursor: "pointer", color: color(on ? "ink" : "dim"), "font-weight": on ? 700 : undefined, background: on ? color("shade") : undefined, "box-shadow": on ? `inset 0 -1px 0 0 ${color("ink")}` : undefined }),
        children: spans([tab.label], tab, "label"),
      });
    });
    // every child is drawn, so a hidden one keeps its scroll positions; `visibility` takes it from the pointer and keys
    box.children.forEach((c, i) => {
      const drawn = child(c, i);
      if (i !== shown) drawn.css = `${drawn.css};visibility:hidden`;
      item.children.push(drawn);
    });
  } else if (type === "grid" && o.scrolls) {
    let bottom = box.y;
    const first = box.children.find((row) => row.props.header)?.y ?? box.y;
    box.children.forEach((row, i) => {
      if (!row.props.header) { item.children.push(child(row, i)); return; }
      const flow = { display: "block", top: px(row.y - first), "margin-top": px(row.y - bottom), "margin-left": px(row.x - box.x) };
      bottom = row.y + row.h;
      item.children.push(child(row, i, { flow }));
    });
  } else {
    box.children.forEach((c, i) => {
      const drawn = child(c, i);
      // with nothing to scroll a header row does not move, and is painted all the same
      if (c.type === "gridRow" && c.props.header && !c.props.background) drawn.css = `${drawn.css};background:${color("paper")}`;
      item.children.push(drawn);
    });
  }
  if (props.scroll) item.children.push({ key: "content", tag: "div", attrs: {}, children: [], css: css({ position: "absolute", left: "0px", top: "0px", width: "1px", height: px(content), "pointer-events": "none", visibility: "hidden" }) });
  // the browser's own bar would take width the solver did not leave, so this one lies over the content, as the
  // picture's does; its `top` is panel-patch.js's `follow`
  if (overfull) item.children.push({ key: "bar", tag: "div", attrs: {}, meta: { thumb: true }, children: [], css: css({ position: "absolute", left: px(box.w - BAR_WIDE), width: px(BAR_WIDE), height: px(thumbHeight(box.h, content)), background: color("dim"), opacity: 0.6, "pointer-events": "none", "z-index": 2 }) });
  return item;
}

/**
 * A solved panel as the elements a page shows.
 * @param {Box} root  `solve`'s root
 * @param {Map<string, number>} tabs  the child each tabs box shows, by the `id` its labels' `tab` gives; the first if absent
 * @returns {Item}
 */
export const drawPanel = (root, tabs) => draw(root, { x: 0, y: 0 }, { key: root.type, id: root.type, scrolls: false, tabs });
