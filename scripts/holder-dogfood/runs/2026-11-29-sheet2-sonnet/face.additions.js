// Added to the `face` Dialect, inside its ports.out, beside `measures`:
weights: {
  seam: "list<f64, 801>",
  declared: (record) => [...new Set((record.cut ?? []).map((cut) => cut.weight))],
  note: "the weights this face has a cut for, known when it is built",
},
