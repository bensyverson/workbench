// The piano roll's picture: a pure function of the snapshot. No frame, so the markup is laid out in
// CSS pixels and the view's cell scrolls when the pattern is wider or taller than it.
const ROW = 14;      // pixels per pitch
const COL = 22;      // pixels per beat
const GUT = 48;      // the pitch labels' gutter
const RULER = 18;    // the beat numbers' strip

const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const pitchName = (p) => `${NAMES[p % 12]}${Math.floor(p / 12) - 1}`;

export function render(snapshot) {
  const { span, low, high, notes, playhead } = snapshot.state;
  const rows = high - low + 1;
  const width = GUT + span * COL;
  const height = RULER + rows * ROW;
  const rowTop = (p) => RULER + (high - p) * ROW;
  const beatLeft = (b) => GUT + b * COL;

  let html = `<div style="position:relative;width:${width}px;height:${height}px;font:11px sans-serif;user-select:none">`;

  // Beat numbers, every four beats.
  for (let b = 0; b < span; b += 4) {
    html += `<div style="position:absolute;left:${beatLeft(b)}px;top:0px;width:${4 * COL}px;height:${RULER}px;color:#555">${b + 1}</div>`;
  }

  // Pitch rows: a label, then one clickable cell for each beat. A click sends the beat and the pitch.
  for (let p = high; p >= low; p--) {
    const top = rowTop(p);
    const black = [1, 3, 6, 8, 10].includes(p % 12);
    html += `<div style="position:absolute;left:0px;top:${top}px;width:${GUT - 4}px;height:${ROW}px;text-align:right;color:#333">${pitchName(p)}</div>`;
    for (let b = 0; b < span; b++) {
      html += `<div wb-control="cell" wb-value='{"index": ${b}, "on": true, "velocity": ${p}}' style="position:absolute;left:${beatLeft(b)}px;top:${top}px;width:${COL - 1}px;height:${ROW - 1}px;background:${black ? "#e8e8e8" : "#fafafa"};border-top:1px solid #ddd"></div>`;
    }
  }

  // Beat groups: a stronger line at each group of four beats.
  for (let b = 0; b <= span; b += 4) {
    html += `<div style="position:absolute;left:${beatLeft(b)}px;top:${RULER}px;width:1px;height:${rows * ROW}px;background:#999;pointer-events:none"></div>`;
  }

  // Notes: a bar over the beats it lasts. A click on the bar sends its start cell, which removes the
  // note. Under the bar, a native range input is the length handle: its value is the length, and a
  // drag sends the note's id with the new length.
  for (const n of notes) {
    const top = rowTop(n.pitch);
    const left = beatLeft(n.start);
    const barWidth = n.length * COL - 3;
    html += `<div wb-control="cell" wb-value='{"index": ${n.start}, "on": true, "velocity": ${n.pitch}}' style="position:absolute;left:${left + 1}px;top:${top + 1}px;width:${barWidth}px;height:${ROW - 7}px;background:#3b7dd8;border-radius:3px;cursor:pointer"></div>`;
    const most = span - n.start;
    html += `<input type="range" min="1" max="${most}" value="${n.length}" wb-control="handle" wb-field="velocity" wb-value='{"index": ${n.id}, "on": true}' style="position:absolute;left:${left + 1}px;top:${top + ROW - 6}px;width:${most * COL - 3}px;height:6px;margin:0"/>`;
  }

  // The playhead: a line at the current beat, passing clicks through.
  html += `<div style="position:absolute;left:${beatLeft(playhead)}px;top:${RULER}px;width:2px;height:${rows * ROW}px;background:#e44;pointer-events:none"></div>`;

  html += `</div>`;
  return html;
}
