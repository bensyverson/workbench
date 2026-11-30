import { defineDialect, exact, list, struct } from "kit/define";

// A reading list on shelves (a fixture of the render view's drag, not a game): each book stands on one shelf. A drag
// moves a book to another shelf, and a click stars it. Both arrive on one input, as one record Control.

export const shelfDialect = defineDialect({
  name: "shelf",
  numberType: "f64",
  text: (s) => s.books.map((b) => `book ${b.id} on shelf ${b.shelf}${b.starred ? ", starred" : ""}`).join("\n"),
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: {
    books: list(struct({ id: "f64", shelf: "f64", starred: "bool" }), 8),
    carried: "f64", mark: "f64",
  },
  ports: {
    in: {
      move: {
        seam: "Event<{ id: f64, shelf: f64 = -1, phase: 'preview' | 'commit' | 'cancel' | 'outside' = 'commit' }>",
        note: "a book dragged to a shelf (phase says how far the drag is); a click gives the id alone and stars it",
      },
    },
    out: {},
  },
});
