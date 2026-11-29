const curve = program("curve", "plot", {
  text: `y = x * x - 2
area = integral(y, 0, 2)`,
});

page(
  column(
    row(
      column(
        editor(curve),
        tabs({ Problems: problems(curve), Log: log() }),
      ),
      column(curve.view("graph"), curve.knob("zoom")),
      readout(curve.out("area")),
    ),
    transport(),
  ),
  { title: "Parabola" },
);
