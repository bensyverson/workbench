import { esc, frame, sends, SANS, DIM } from "./look.js";

const button = (label, record, active, title) =>
  `<button wb-control="pick" wb-value='${sends(record)}' title="${esc(title)}" style="${SANS};padding:2px 9px;margin:0 4px 3px 0;cursor:pointer;border:1px solid ${active ? "#2d6cdf" : "#9996"};border-radius:5px;background:${active ? "#2d6cdf" : "transparent"};color:${active ? "#fff" : "inherit"}">${esc(label)}</button>`;

export function render(snapshot) {
  const s = snapshot.state;
  const languages = s.languages.map((l) => button(l.title, { language: l.id, example: 0 }, l.id === s.language, l.blurb)).join("");
  const examples = s.samples.map((x, i) => button(x.title, { language: s.language, example: i }, i === s.example, x.note)).join("");
  const blurb = s.languages.find((l) => l.id === s.language);
  const note = s.samples[s.example];
  return frame(
    `<div><b>Language</b>&#160; ${languages}</div>`
    + `<div><b>Example</b>&#160; ${examples}</div>`
    + `<div style="font-weight:600">${esc(note ? note.note : "")}</div>`
    + `<div style="${DIM};font-size:12px">${esc(blurb ? blurb.blurb : "")}</div>`,
    "gap:3px;overflow:auto",
  );
}
