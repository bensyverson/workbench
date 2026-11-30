// Weighted, so a narrow cell shrinks the bar along with the name.
const COLUMNS = [{ fill: 3 }, "fit", "fit", { fill: 1 }];

const select = (zone) => ({ act: "select", with: zone.id });

function zoneRow(ui, zone, selected) {
  const marked = zone.alarm || zone.id === selected;
  const color = zone.alarm ? "bad" : "ink";
  return ui.gridRow(
    {
      key: zone.id,
      send: select(zone),
      background: marked ? "shade" : undefined,
      line: zone.alarm ? true : zone.id === selected ? "left" : undefined,
    },
    ui.text(zone.name, { width: "fill", maxLines: 1, color, bold: zone.alarm || zone.id === selected }),
    ui.text(`${zone.temp.toFixed(1)}°`, { width: "fill", align: "end", color }),
    ui.text(`${Math.round(zone.humidity)}%`, { width: "fill", align: "end", color }),
    ui.meter({ min: 0, max: 100, value: zone.humidity, tone: zone.alarm ? "bad" : "accent" }),
  );
}

function header(ui) {
  const head = (label, align) => ui.text(label, { color: "dim", width: "fill", align });
  return ui.gridRow(
    { line: "bottom" },
    head("Zone", "start"),
    head("Temp", "end"),
    head("Hum.", "end"),
    null,
  );
}

function detail(ui, zone) {
  return ui.col(
    { gap: 4, pad: [4, 6], line: "top" },
    ui.text(zone.name, { bold: true, maxLines: 1, width: "fill" }),
    ui.row(
      { gap: 6, justifyContent: "space_between" },
      ui.text(`Target ${zone.target.toFixed(1)}°`),
      zone.alarm ? ui.text("ALARM", { color: "bad", bold: true }) : null,
    ),
    ui.slider({
      min: 0,
      max: 50,
      step: 0.5,
      value: zone.target,
      send: { control: "zone", field: "target", value: { id: zone.id } },
    }),
    ui.button(zone.fan ? "Turn fan off" : "Turn fan on", {
      disabled: zone.alarm,
      send: { control: "zone", value: { id: zone.id, fan: !zone.fan } },
    }),
  );
}

export function layout(snapshot, ui) {
  const { zones, selected } = snapshot;
  if (zones.length === 0) {
    return ui.col(
      { height: "fill", pad: 6, justifyContent: "center", alignItems: "center" },
      ui.text("No zones", { color: "dim" }),
    );
  }
  const current = zones.find((zone) => zone.id === selected);
  return ui.col(
    { height: "fill" },
    ui.col(
      { height: "fill", scroll: true },
      ui.grid(
        { columns: COLUMNS, gap: 6, pad: [2, 6] },
        header(ui),
        ...zones.map((zone) => zoneRow(ui, zone, selected)),
      ),
    ),
    current ? detail(ui, current) : null,
  );
}

const zone = (i, extra) => ({
  id: `z${i}`,
  name: `Zone ${i}`,
  temp: 18 + (i % 12),
  humidity: 40 + ((i * 7) % 55),
  target: 22,
  fan: i % 2 === 0,
  alarm: false,
  ...extra,
});

const three = [
  zone(1, { name: "Seedlings" }),
  zone(2, { name: "Tomatoes", alarm: true, temp: 41.5 }),
  zone(3, { name: "Orchids" }),
];

const forty = Array.from({ length: 40 }, (_, i) => zone(i + 1, { alarm: i % 9 === 4 }));

const long = [
  zone(1, { name: "North glasshouse propagation bench with the heated mats A1x" }),
  zone(2, {
    name: "South glasshouse tropical collection, upper shelving, row 2",
    alarm: true,
    temp: 50,
    humidity: 100,
  }),
  zone(3, { name: "W".repeat(60), temp: 0, humidity: 0 }),
];

export const previews = {
  none: { size: [400, 300], snapshot: { zones: [], selected: "" } },
  three: { size: [400, 300], snapshot: { zones: three, selected: "" } },
  forty: { size: [400, 300], snapshot: { zones: forty, selected: "z5" } },
  long: { size: [400, 300], snapshot: { zones: long, selected: "z2" } },
  narrow: { size: [240, 300], snapshot: { zones: long, selected: "z1" } },
};
