// A piano roll: 16 steps across, pitches 48 to 71 down. The frame's y grows
// downward from the top row, so row 0 is the highest pitch.

const LOW = 48;
const HIGH = 71;
const STEPS = 16;

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

// wb-value is written in single quotes, so the JSON is escaped as text.
const attr = (record) => esc(JSON.stringify(record));

const rowOf = (pitch) => HIGH - pitch;

function emptyCell(pitch, start) {
  const value = attr({ op: "add", pitch, start });
  return `<rect x="${start}" y="${rowOf(pitch)}" width="1" height="1" wb-control="edit" wb-value='${value}'/>`;
}

// The body moves the note (a drag with the pointer's own point); the left
// glyph removes it (a click); the handle at the right end resizes it.
function noteMarks({ id, pitch, start, length }) {
  const y = rowOf(pitch);
  const move = attr({ op: "move", id });
  const remove = attr({ op: "remove", id });
  const resize = attr({ op: "resize", id });
  return [
    `<rect x="${start}" y="${y}" width="${length}" height="1" wb-drag="edit" wb-value='${move}' wb-point="at" wb-phase="phase"/>`,
    `<rect x="${start}" y="${y}" width="0.35" height="1" wb-control="edit" wb-value='${remove}'/>`,
    `<circle wb-drag="edit" wb-value='${resize}' wb-point="at" wb-phase="phase" wb-at="${start + length} ${y + 0.5}" r="4"/>`,
  ].join("");
}

export function render(snapshot) {
  const cells = [];
  for (let pitch = HIGH; pitch >= LOW; pitch--) {
    for (let start = 0; start < STEPS; start++) cells.push(emptyCell(pitch, start));
  }
  const notes = snapshot.state.notes.map(noteMarks).join("");
  return `<svg>${cells.join("")}${notes}</svg>`;
}
