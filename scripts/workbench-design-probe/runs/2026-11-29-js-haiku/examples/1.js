const curve = program("curve", "plot", {
  text: `y = x * x - 2
area = integral(y, 0, 2)`,
});

page(
  column(
    row(
      column(editor(curve), problems(curve)),
      column(curve.view("graph"), curve.knob("zoom")),
    ),
    transport(),
  ),
  { title: "Parabola" },
);
