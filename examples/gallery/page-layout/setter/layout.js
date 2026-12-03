// Breaks text into words, lines and pages from a metrics table. Plain data in and out.

const EPS = 1e-6;

function measurer(metrics, size) {
  const scale = size / 1000;
  return (ch) => {
    const code = ch.codePointAt(0);
    const w = code >= 32 && code <= 126 ? metrics.advance[code - 32] : metrics.fallback;
    return w * scale;
  };
}

const widthOf = (width, text) => [...text].reduce((sum, ch) => sum + width(ch), 0);

// A word wider than the room is cut into pieces, each ending in a hyphen but the last.
function pieces(width, word, room) {
  const out = [];
  let rest = [...word];
  while (rest.length > 1 && widthOf(width, rest) > room) {
    let n = 1;
    while (n < rest.length - 1 && widthOf(width, rest.slice(0, n + 1)) + width("-") <= room) n++;
    out.push(rest.slice(0, n).join("") + "-");
    rest = rest.slice(n);
  }
  out.push(rest.join(""));
  return out;
}

function firstFit(words, space, roomOf) {
  const lines = [];
  let line = [];
  let used = 0;
  for (const word of words) {
    const next = line.length === 0 ? word.w : used + space + word.w;
    if (line.length > 0 && next > roomOf(lines.length) + EPS) {
      lines.push(line);
      line = [word];
      used = word.w;
    } else {
      line.push(word);
      used = next;
    }
  }
  if (line.length > 0) lines.push(line);
  return lines;
}

// Least sum of squared leftover room over every line but the last.
function balanced(words, space, roomOf) {
  const n = words.length;
  const cost = new Array(n + 1).fill(Infinity);
  const end = new Array(n).fill(n);
  cost[n] = 0;
  for (let i = n - 1; i >= 0; i--) {
    const room = roomOf(i === 0 ? 0 : 1);
    let used = -space;
    for (let j = i; j < n; j++) {
      used += space + words[j].w;
      if (used > room + EPS && j > i) break;
      const slack = Math.max(0, room - used);
      const c = (j === n - 1 ? 0 : slack * slack) + cost[j + 1];
      if (c < cost[i]) {
        cost[i] = c;
        end[i] = j + 1;
      }
    }
  }
  const lines = [];
  for (let i = 0; i < n; i = end[i]) lines.push(words.slice(i, end[i]));
  return lines;
}

// How many of a paragraph's remaining lines go on this page.
function take(left, fit, keep, pageEmpty) {
  if (left <= fit) return left;
  let n = fit;
  if (keep) {
    if (left - n < 2) n = left - 2;
    if (n < 2) n = 0;
  }
  return n <= 0 && pageEmpty ? Math.max(1, Math.min(fit, left)) : Math.max(0, n);
}

export function setText(text, metrics, settings) {
  const { measure, height, size, indent, gap, align, breaks, keep } = settings;
  const width = measurer(metrics, size);
  const space = width(" ");
  const lead = (metrics.line * size) / 1000;
  const paragraphs = text.split(/\n+/).map((p) => p.split(/\s+/).filter(Boolean)).filter((p) => p.length > 0);
  const out = { words: [], pages: 0, lines: 0, broken: 0, loosest: 1, ragged: 0 };
  const perPage = Math.max(1, Math.floor((height + EPS) / lead));
  let page = 0;
  let y = 0;
  let raggedLines = 0;
  paragraphs.forEach((paragraph, pi) => {
    const first = pi === 0 || align === "center" || align === "right" ? 0 : Math.min(indent, measure / 2);
    const roomOf = (line) => measure - (line === 0 ? first : 0);
    const words = [];
    for (const word of paragraph) {
      const cut = pieces(width, word, measure - first);
      if (cut.length > 1) out.broken++;
      for (const t of cut) words.push({ t, w: widthOf(width, t) });
    }
    const lines = (breaks === "balanced" ? balanced : firstFit)(words, space, roomOf);
    if (y > 0) y += gap * lead;
    let done = 0;
    while (done < lines.length) {
      const fit = Math.max(0, Math.floor((height - y + EPS) / lead));
      const n = take(lines.length - done, y === 0 ? perPage : fit, keep, y === 0);
      if (n === 0) {
        page++;
        y = 0;
        continue;
      }
      for (let k = 0; k < n; k++, done++) {
        const line = lines[done];
        const last = done === lines.length - 1;
        const room = roomOf(done);
        const natural = line.reduce((s, w) => s + w.w, 0) + space * (line.length - 1);
        const slack = Math.max(0, room - natural);
        let gapWidth = space;
        let x = done === 0 ? first : 0;
        if (align === "justify" && !last && line.length > 1) {
          gapWidth = space + slack / (line.length - 1);
          if (space > 0) out.loosest = Math.max(out.loosest, gapWidth / space);
        } else if (align === "center") x += slack / 2;
        else if (align === "right") x += slack;
        if (!last && align !== "justify") {
          out.ragged += slack;
          raggedLines++;
        }
        for (const word of line) {
          out.words.push({ page, x, y, w: word.w, t: word.t });
          x += word.w + gapWidth;
        }
        y += lead;
        out.lines++;
      }
      if (done < lines.length) {
        page++;
        y = 0;
      }
    }
  });
  return {
    ...out,
    ragged: raggedLines > 0 ? out.ragged / raggedLines : 0,
    pages: out.words.length > 0 ? page + 1 : 0,
    perPage,
    leadPt: lead,
    ascentPt: (metrics.ascent * size) / 1000,
    family: metrics.family,
  };
}
