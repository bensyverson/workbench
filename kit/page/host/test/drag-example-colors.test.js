// The drag example paints its own pale cards, so it sets their text color too: the page's ink is near white in dark mode.
import { test } from "node:test";
import assert from "node:assert/strict";

// by URL: the type check leaves the example packages out, and a literal import would bring this one in
const { render } = await import(new URL("../../../../examples/drag/shelf/shelf-list.js", import.meta.url).href);

test("a book that paints its background sets its text color", () => {
  const markup = render({ state: { books: [{ id: 1, shelf: 0, starred: false }, { id: 2, shelf: 1, starred: true }], carried: 2, mark: -1 } });
  const styles = [...markup.matchAll(/id="book-\d+"[^>]*style="([^"]*)"/g)].map((m) => m[1]);
  assert.equal(styles.length, 2);
  for (const style of styles) {
    assert.match(style, /(^|;)background:/);
    assert.match(style, /(^|;)color:/);
  }
});
