const heading = (ui, items) => {
  const low = items.filter((item) => item.count < item.reorderAt).length;
  return ui.text(`${items.length} items, ${low} low`, { bold: true, wrap: true, width: 'fill' });
};

const columns = ['fill', 56, 48];

const line = (ui, item) => {
  const low = item.count < item.reorderAt;
  const color = low ? 'bad' : 'ink';
  const send = { act: 'open', with: item.id };
  return ui.grid(
    { columns, gap: 6, key: item.id, send },
    [
      ui.text(item.name, { color, bold: low, width: 'fill', wrap: true }),
      ui.text(item.shelf, { color, bold: low, width: 'fill', wrap: true }),
      ui.text(String(item.count), { color, bold: low, width: 'fill', wrap: true, align: 'end' }),
    ],
  );
};

export function layout(snapshot, ui) {
  const { items } = snapshot;
  return ui.col(
    { height: 'fill', pad: 6, gap: 4 },
    heading(ui, items),
    items.length === 0
      ? ui.text('No items in stock.', { color: 'dim' })
      : ui.col({ height: 'fill', scroll: true }, ...items.map((item) => line(ui, item))),
  );
}

const few = [
  { id: 'a1', name: 'Hex bolt M6', shelf: 'A-01', count: 240, reorderAt: 100 },
  { id: 'a2', name: 'Washer 6mm', shelf: 'A-02', count: 12, reorderAt: 50 },
  { id: 'b7', name: 'Wood glue', shelf: 'B-07', count: 3, reorderAt: 5 },
];

const many = Array.from({ length: 200 }, (_, i) => ({
  id: `m${i}`,
  name: `Part number ${i}`,
  shelf: `C-${i % 30}`,
  count: (i * 37) % 1000,
  reorderAt: 100,
}));

const long = [
  {
    id: 'l1',
    name: 'Stainless steel countersunk self-tapping screw with cross recess, 4.2 x 38 mm, A2',
    shelf: 'LONG-SHELF-NAME-12',
    count: 1234567,
    reorderAt: 2000000,
  },
  { id: 'l2', name: 'W'.repeat(80), shelf: 'D-04', count: 8, reorderAt: 2 },
];

export const previews = {
  empty: { size: [360, 240], snapshot: { items: [] } },
  few: { size: [360, 240], snapshot: { items: few } },
  many: { size: [360, 240], snapshot: { items: many } },
  long: { size: [360, 240], snapshot: { items: long } },
  narrow: { size: [220, 240], snapshot: { items: long } },
};
