// Where a person's arrangement is kept: the browser's localStorage, which an artifact's frame may refuse (by throwing at
// the access, at a read or at a write). Every call here survives that: the arrangement then lasts the visit.

import { deserialize, serialize } from "./dock-model.js";

/** @import { DockLayout } from "./dock-model.js" */
/** @typedef {{ getItem: (k: string) => string | null, setItem: (k: string, v: string) => void, removeItem: (k: string) => void }} DockStorage */

/**
 * The browser's localStorage, or null where there is none to be had.
 * @param {any} [scope] @returns {DockStorage | null}
 */
export function safeStorage(scope = globalThis) {
  try {
    const s = scope.localStorage;
    return s && typeof s.getItem === "function" ? s : null;
  } catch { return null; }
}

/** @param {DockStorage | null} storage @param {string} key @returns {string | null} */
export function readStored(storage, key) {
  try { return storage?.getItem(key) ?? null; } catch { return null; }
}

/** @param {DockStorage | null} storage @param {string} key @param {DockLayout} layout @returns {boolean} whether it was kept */
export function writeStored(storage, key, layout) {
  try { if (!storage) return false; storage.setItem(key, serialize(layout)); return true; } catch { return false; }
}

/** @param {DockStorage | null} storage @param {string} key */
export function clearStored(storage, key) {
  try { storage?.removeItem(key); } catch { /* nothing kept to remove */ }
}

/**
 * The stored arrangement for the views that exist now, or `fallback` where none was kept or it is not one.
 * @param {DockStorage | null} storage @param {string} key @param {string[]} known @param {DockLayout} fallback @returns {DockLayout}
 */
export const loadLayout = (storage, key, known, fallback) => deserialize(readStored(storage, key), known, fallback);
