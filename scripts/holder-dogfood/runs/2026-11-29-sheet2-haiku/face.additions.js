// Lines the `face` Dialect's author adds. They go in defineDialect's `ports.out`, beside `measures`.
// Nothing else in the face language changes.

export const faceAdditions = {
  ports: {
    out: {
      weights: {
        seam: "list<f64, 801>",   // 801: every whole weight from 100 to 900, one cut each (my assumption)
        declared: (record) => (record.cut ?? []).map((c) => c.weight),   // assumes the cut slot is `cut`, one decl whose record is a list of its args
        note: "the weight of each cut this face has, in the order written; a sheet checks its text boxes against this",
      },
    },
  },
};
