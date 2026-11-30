import { defineRuntime } from "kit/define";
import { shelf } from "./shelf.grammar.js";

// A preview only marks the shelf the book would land on, so no target moves under the pointer. A commit with a shelf
// moves the book; a commit without one is a click.
const move = (s, r) => {
  if (r.phase === "preview") return { ...s, carried: r.id, mark: r.shelf };
  if (r.phase === "outside") return { ...s, mark: -1 };
  const books = r.phase === "cancel" ? s.books : s.books.map((b) => (b.id !== r.id ? b : r.shelf < 0 ? { ...b, starred: !b.starred } : { ...b, shelf: r.shelf }));
  return { books, carried: -1, mark: -1 };
};

export const shelfRuntime = defineRuntime(shelf, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { move: 32 } },
  init: (record) => ({ books: (record.book ?? []).map((b, i) => ({ id: i + 1, shelf: b.on, starred: false })), carried: -1, mark: -1 }),
  step: (s, { inputs }) => inputs.move.reduce(move, s),
});
