// The cover over a locked page (`LOCKED`): up while the views wait for a gesture, gone after it, never stacked.
import { test } from "node:test";
import assert from "node:assert/strict";
import { LOCK_ATTR, LOCK_TEXT, createLockOverlay } from "../lock-overlay.js";
import { installViewDom } from "./view-dom.mjs";

test("the cover goes up on a lock, once, says what to do, and comes down on the unlock", () => {
  const { doc, root } = installViewDom();
  const cover = createLockOverlay(doc, root);
  assert.equal(cover.shown, false);
  cover.set(true);
  cover.set(true);
  const marked = root.childNodes.filter((n) => n.getAttribute?.(LOCK_ATTR) !== null && n.getAttribute?.(LOCK_ATTR) !== undefined);
  assert.equal(marked.length, 1, "one cover however many locks");
  assert.equal(marked[0].textContent, LOCK_TEXT);
  assert.match(marked[0].getAttribute("style"), /pointer-events:none/, "it never takes the gesture itself");
  cover.set(false);
  assert.equal(cover.shown, false);
  assert.equal(root.childNodes.length, 0);
  cover.set(false);
  cover.set(true);
  assert.equal(root.childNodes.length, 1, "it can lock again, for the next run");
});
