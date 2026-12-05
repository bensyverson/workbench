// Applies the core's DOM patches by node id and forwards events from the nodes it was told to
// listen on. It knows nothing about what the nodes mean.
import { EVENT, OP, PATCH_ARGS, ROOT_NODE } from "./abi.js";

const SVG_NS = "http://www.w3.org/2000/svg";

/** Properties a browser keeps apart from the attribute of the same name once the user has touched it. */
const LIVE_PROPS = new Set(["value", "selected", "checked"]);

/**
 * @param {HTMLElement} root the element node id 0 names
 * @param {{ event: (node: number, kind: number, value: number) => void, mountEditor: (id: number, parent: HTMLElement) => void }} hooks
 */
export function createDom(root, hooks) {
  /** @type {Map<number, Element>} */
  const nodes = new Map([[ROOT_NODE, root]]);

  const need = (/** @type {number} */ id) => {
    const el = nodes.get(id);
    if (!el) throw new Error(`patch names node ${id}, which does not exist`);
    return el;
  };

  /** Forgets the ids of the nodes inside `el` (and `el` itself when `self`). */
  const forget = (/** @type {Element} */ el, /** @type {boolean} */ self) => {
    for (const [k, v] of nodes) if (k !== ROOT_NODE && (self ? v === el || el.contains(v) : v !== el && el.contains(v))) nodes.delete(k);
  };

  /** @param {import("./abi.js").Frame} f */
  function apply(f) {
    const p = f.patches;
    const s = f.str;
    for (let i = 0; i < p.length; ) {
      const op = p[i];
      const a = p.subarray(i + 1, i + 1 + PATCH_ARGS[op - 1]);
      i += 1 + PATCH_ARGS[op - 1];
      switch (op) {
        case OP.CREATE: {
          const tag = s(a[3], a[4]);
          const el = a[2] ? document.createElementNS(SVG_NS, tag) : document.createElement(tag);
          need(a[1]).appendChild(el);
          nodes.set(a[0], el);
          break;
        }
        case OP.ATTR: {
          const el = need(a[0]);
          const name = s(a[1], a[2]), value = s(a[3], a[4]);
          el.setAttribute(name, value);
          if (LIVE_PROPS.has(name)) /** @type {any} */ (el)[name] = name === "value" ? value : true;
          break;
        }
        case OP.TEXT:
          need(a[0]).textContent = s(a[1], a[2]);
          break;
        case OP.CLEAR: {
          const el = need(a[0]);
          forget(el, false);
          el.textContent = "";
          break;
        }
        case OP.REMOVE: {
          const el = need(a[0]);
          forget(el, true);
          el.remove();
          break;
        }
        case OP.LISTEN: {
          const id = a[0], kind = a[1];
          const el = need(id);
          if (kind === EVENT.CLICK) el.addEventListener("click", () => hooks.event(id, kind, 0));
          else if (kind === EVENT.CHANGE) {
            el.addEventListener("change", () => hooks.event(id, kind, /** @type {HTMLSelectElement} */ (el).selectedIndex));
          }
          break;
        }
        case OP.EDITOR: {
          const host = document.createElement("div");
          need(a[1]).appendChild(host);
          nodes.set(a[0], host);
          hooks.mountEditor(a[0], host);
          break;
        }
        default:
          throw new Error(`unknown patch opcode ${op}`);
      }
    }
  }

  /** Forgets every node but the root, for a restarted core. */
  function reset() {
    root.textContent = "";
    nodes.clear();
    nodes.set(ROOT_NODE, root);
  }

  return { apply, reset, count: () => nodes.size };
}

/**
 * The requests a frame carries, as plain records, for the caller to carry out.
 * @param {import("./abi.js").Frame} f
 * @returns {Array<{ kind: number, a: number, b: number, c: number, d: number, e: number }>}
 */
export function requestsOf(f) {
  const r = f.requests;
  const out = [];
  for (let i = 0; i + 5 < r.length; i += 6) out.push({ kind: r[i], a: r[i + 1], b: r[i + 2], c: r[i + 3], d: r[i + 4], e: r[i + 5] });
  return out;
}
