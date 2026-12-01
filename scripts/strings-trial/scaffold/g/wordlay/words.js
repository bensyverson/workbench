// @ts-nocheck
// The words of the text, each with where it starts and how wide it is.
export function layout(snapshot, ui) {
  const s = snapshot.state;
  const rows = s.words.slice(0, 40).map((w, i) => ui.text(`${w.x.toFixed(3)}  +${w.width.toFixed(3)}  ${w.text}`, { key: `w${i}` }));
  return ui.col({ pad: 8, scroll: true, height: "fill" }, ui.text(`${s.count} words, ${s.total.toFixed(3)} wide`, { bold: true }), ...rows);
}

const sample = { text: "a b", count: 2, total: 1.5, words: [{ text: "a", start: 0, width: 0.5, x: 0 }, { text: "b", start: 2, width: 0.75, x: 0.75 }] };
export const previews = { words: { size: [300, 120], snapshot: { T: 0, state: sample, params: {}, ranges: {}, outputs: {}, reads: {}, grips: [], frame: null, status: { paused: false, live: true } } } };
