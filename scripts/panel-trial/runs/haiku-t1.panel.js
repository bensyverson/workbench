export function layout(snapshot, ui) {
  const items = snapshot.items;
  const low = items.filter((item) => item.count < item.reorderAt).length;

  const heading = ui.row(
    { pad: [4, 8] },
    ui.text(`${items.length} ${items.length === 1 ? "item" : "items"}, ${low} low`, { bold: true }),
  );

  const itemCells = (item) => {
    const isLow = item.count < item.reorderAt;
    const send = { act: "open", with: { id: item.id } };
    const style = isLow ? { color: "bad", bold: true } : {};
    return [
      ui.text(item.name, { ...style, wrap: true, width: "fill", send, key: item.id }),
      ui.text(item.shelf, { ...style, send }),
      ui.text(String(item.count), { ...style, width: "fill", align: "end", send }),
    ];
  };

  const body = items.length === 0
    ? ui.text("No items", { color: "dim" })
    : ui.grid(
        { columns: ["fill", "fit", "fit"], gap: 8 },
        ...items.map(itemCells),
      );

  return ui.col(
    { height: "fill", pad: [6, 0] },
    heading,
    ui.col({ height: "fill", scroll: true, pad: [0, 8] }, body),
  );
}

const SHELVES = ["A1", "B2", "C3", "D4"];

const few = {
  items: [
    { id: "s1", name: "Hex bolt M8", shelf: "A1", count: 40, reorderAt: 10 },
    { id: "s2", name: "Washer, flat", shelf: "A1", count: 3, reorderAt: 10 },
    { id: "s3", name: "Gasket 40 mm", shelf: "B2", count: 12, reorderAt: 12 },
    { id: "s4", name: "Bracket", shelf: "C3", count: 0, reorderAt: 5 },
  ],
};

const many = {
  items: Array.from({ length: 200 }, (_, i) => ({
    id: `m${i}`,
    name: `Part ${String(i + 1).padStart(3, "0")}`,
    shelf: SHELVES[i % SHELVES.length],
    count: (i * 7) % 30,
    reorderAt: 10,
  })),
};

const longName = "Galvanized steel reinforced shelf bracket, heavy duty, 300 mm, pack of twelve units";

const long = {
  items: [
    { id: "l1", name: longName, shelf: "A1", count: 2, reorderAt: 5 },
    { id: "l2", name: `${longName} (spare)`, shelf: "B2", count: 9, reorderAt: 5 },
    { id: "l3", name: "Short", shelf: "C3", count: 7, reorderAt: 5 },
  ],
};

export const previews = {
  empty: { size: [360, 240], snapshot: { items: [] } },
  few: { size: [360, 240], snapshot: few },
  many: { size: [360, 240], snapshot: many },
  long: { size: [360, 240], snapshot: long },
  narrow: { size: [220, 240], snapshot: long },
};
