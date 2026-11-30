// Piano roll: pitches 48 to 71 (the top row is 71), 16 steps. One cell is one frame unit,
// so the frame is [0, 0] to [16, 24] with y = 71 - pitch.

const LOW = 48;
const HIGH = 71;
const STEPS = 16;

// Every gesture sends a vector Control's record: { value: [pitch, step] }.
const vec = (pitch, start) => `{"value": [${pitch}, ${start}]}`;

export function render(snapshot) {
  const cells = [];
  for (let pitch = HIGH; pitch >= LOW; pitch--) {
    for (let start = 0; start < STEPS; start++) {
      const v = vec(pitch, start);
      // wb-value is the click (addNote); wb-over is where a dragged note lands.
      cells.push(
        `<rect x="${start}" y="${HIGH - pitch}" width="1" height="1" fill="transparent" stroke="#8884"` +
          ` wb-control="addNote" wb-value='${v}' wb-over='${v}'/>`,
      );
    }
  }

  const notes = [];
  for (const note of snapshot.state.notes) {
    const v = vec(note.pitch, note.start);
    const y = HIGH - note.pitch;
    // The body is the handle of a move; its child is the click that removes the note.
    notes.push(
      `<g wb-drag="moveNote" wb-value='${v}'>` +
        `<rect x="${note.start}" y="${y}" width="${note.length}" height="1" fill="#2563eb"` +
        ` wb-control="removeNote" wb-value='${v}'/>` +
        `</g>`,
    );
    // The right end is a separate handle for a resize, drawn on top of the body.
    notes.push(
      `<rect x="${note.start + note.length - 0.25}" y="${y}" width="0.25" height="1" fill="#1e3a8a"` +
        ` wb-drag="resizeNote" wb-value='${v}'/>`,
    );
  }

  return `<svg>${cells.join("")}${notes.join("")}</svg>`;
}
