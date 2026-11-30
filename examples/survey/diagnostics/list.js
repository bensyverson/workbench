// Every diagnostic, grouped by what listed it, errors first. One that has a file and a line is pressed to show it.

const errorsFirst = (a, b) => (a.severity === "error" ? 0 : 1) - (b.severity === "error" ? 0 : 1);

// the groups in the order they are first listed, then those with an error before those with none
function groups(diagnostics) {
  const by = new Map();
  diagnostics.forEach((diagnostic, at) => {
    if (!by.has(diagnostic.source)) by.set(diagnostic.source, []);
    // its place in the list is its key: the list may repeat an entry
    by.get(diagnostic.source).push({ diagnostic, at });
  });
  return [...by]
    .map(([source, items]) => ({ source, items: items.sort((a, b) => errorsFirst(a.diagnostic, b.diagnostic)) }))
    .sort((a, b) => errorsFirst(a.items[0].diagnostic, b.items[0].diagnostic));
}

function entry(ui, { diagnostic: d, at }) {
  const wrapped = (text, props) => ui.text(text, { wrap: true, width: "fill", ...props });
  const shows = d.file !== undefined && d.line !== undefined;
  const place = d.file === undefined ? null : d.line === undefined ? d.file : `${d.file}:${d.line}`;
  return ui.col({ key: at, pad: [3, 6], line: "bottom", ...(shows ? { send: { act: "reveal", with: { file: d.file, line: d.line } } } : {}) },
    ui.row({ gap: 8 },
      ui.text(d.code, { bold: true, color: d.severity === "error" ? "bad" : "warn" }),
      ui.text(d.severity, { color: "dim" })),
    place === null ? null : wrapped(place, { color: shows ? "accent" : "dim" }),
    wrapped(d.message),
    d.fix === undefined ? null : wrapped(`fix: ${d.fix}`, { color: "dim" }));
}

export function layout({ diagnostics }, ui) {
  const body = diagnostics.length
    ? groups(diagnostics).map(({ source, items }) => ui.col({ key: source },
      // a source can be long (it may name a package), so it wraps where a heading piece would cut it
      ui.row({ gap: 8, pad: [2, 6], line: "bottom" },
        ui.text(source, { bold: true, wrap: true, width: "fill" }),
        ui.text(String(items.length), { color: "dim" })),
      ...items.map((item) => entry(ui, item))))
    : [ui.piece.empty("No problems")];
  return ui.col({ height: "fill", scroll: true, gap: 6 }, ...body);
}

const unwired = {
  source: "composition", code: "S120", severity: "warning",
  message: "part 'scout' declares the Control 'drive', and nothing wires scout.in.drive",
  fix: "wire it: .wire(page.out.drive, scout.in.drive)", file: "workbench.js", line: 30,
  text: "S120 part 'scout' declares the Control 'drive', and nothing wires scout.in.drive",
};
const threw = {
  source: "package tally", code: "W001", severity: "error",
  message: "log.view.list's layout threw at T = 0: marks is not iterable",
  fix: "layout is total: return a node for every snapshot", file: "list.js",
  text: "W001 log.view.list's layout threw at T = 0",
};
const stopped = { source: "run", code: "N008", severity: "error", message: "reach is outside 2..20", text: "N008 reach is outside 2..20" };
const long = {
  source: "package a-package-with-a-long-name", code: "S206", severity: "warning",
  message: "from ground.out.taken to log.in.mark: the wire drops worth, which log.in.mark does not take, and gives points its default (points: number = 0) in every record; worth is a field of the same kind, which may or may not mean the same",
  fix: 'if points should be a fixed value, set it: .wire(ground.out.taken, log.in.mark, { set: { points: <value> } }); only if worth means what points does, rename it: { rename: { worth: "points" } }',
  file: "a-package-with-a-long-name/a-very-long-module-name.dialect.js", line: 1204,
  text: "S206 the wire drops worth",
};

export const previews = {
  empty: { snapshot: { diagnostics: [] } },
  mixed: { size: [360, 320], snapshot: { diagnostics: [unwired, threw, stopped] } },
  long: { size: [360, 420], snapshot: { diagnostics: [long] } },
  narrow: { size: [180, 480], snapshot: { diagnostics: [long, unwired] } },
};
