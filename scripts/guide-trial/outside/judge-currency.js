// What the currency converter's checks decide, on what was observed. No wb and no servers here (test/outside-judge.test.js).

/** @typedef {Record<string, number>} Rates by currency code, EUR included */
/** @typedef {{ amount: number, from: string, to: string, result: number | null, raw: string }} Conversion `result` is null where the line shows no number */
/** @typedef {{ conversion: Conversion | null, age: number | null, none: boolean }} Shown */
/**
 * @typedef {object} Seen a frame and what may be read in it
 * @property {string[]} text
 * @property {Rates[]} rates the rate sets the Program may be showing
 * @property {number[]} ages the hours its `rates:` line may read
 */

const NUMBER = "-?[\\d,]*\\.?\\d+";

/** @param {string[]} text @returns {Shown} */
export function parseFrame(text) {
  /** @type {Shown} */
  const out = { conversion: null, age: null, none: false };
  for (const l of text) {
    const rates = /^\s*rates\s*:\s*(?:(none)|(\d+)\s*h(?:ours?)?\s+old)\b/i.exec(l);
    if (rates) {
      out.none = rates[1] !== undefined;
      if (rates[2] !== undefined) out.age = Number(rates[2]);
      continue;
    }
    const m = new RegExp(`^\\s*(${NUMBER})\\s+([A-Za-z]{3})\\s*=\\s*(.*?)\\s+([A-Za-z]{3})\\s*$`).exec(l);
    if (!m) continue;
    const number = new RegExp(`^${NUMBER}$`).test(m[3]);
    out.conversion = { amount: Number(m[1].replaceAll(",", "")), from: m[2].toUpperCase(), to: m[4].toUpperCase(), result: number ? Number(m[3].replaceAll(",", "")) : null, raw: m[3] };
  }
  return out;
}

/** Whether `c` is what `rates` give, to two decimals. @param {Conversion} c @param {Rates} rates */
function follows(c, rates) {
  const from = c.from === "EUR" ? 1 : rates[c.from];
  const to = c.to === "EUR" ? 1 : rates[c.to];
  if (from === undefined || to === undefined || c.result === null) return false;
  const want = (c.amount / from) * to;
  return Math.abs(c.result - want) <= 0.0051 + Math.abs(want) * 1e-9;
}

/** A number shown that no rate the Program was given yields. A currency to itself needs no rate. @param {Shown} shown @param {Rates[]} rates */
export function badNumbers(shown, rates) {
  const c = shown.conversion;
  if (c === null || c.result === null) return [];
  if (c.from === c.to) return Math.abs(c.result - c.amount) <= 0.0051 ? [] : [`${c.amount} ${c.from} = ${c.raw} ${c.to}`];
  return rates.some((r) => follows(c, r)) ? [] : [`${c.amount} ${c.from} = ${c.raw} ${c.to} follows from no rate it was given`];
}

/** @param {Seen[]} frames @returns {string[]} what is wrong */
export function judgeWorld(frames) {
  /** @type {string[]} */
  const out = [];
  frames.forEach((f, i) => {
    const at = `frame ${i + 1}`;
    const shown = parseFrame(f.text);
    const c = shown.conversion;
    if (c === null || c.result === null) out.push(`${at}: no conversion line \`<amount> <from> = <result> <to>\` (the text reads ${JSON.stringify(f.text.join(" / "))})`);
    else {
      out.push(...badNumbers(shown, f.rates).map((w) => `${at}: ${w}`));
      if (!/\.\d\d$/.test(c.raw)) out.push(`${at}: ${c.raw} is not to two decimals`);
    }
    if (shown.age === null || !f.ages.includes(shown.age)) out.push(`${at}: the rates read ${shown.age === null ? (shown.none ? "none" : "no age") : `${shown.age} h old`}, want ${[...new Set(f.ages)].join(" or ")} h old`);
  });
  return out;
}

/**
 * The hours a `rates:` line may read `elapsed` hours after a fetch: since the fetch, or since the day the rates are
 * dated (the request's "how old they are" reads either way). @param {number} elapsed @param {number} sinceDate
 */
export const agesFor = (elapsed, sinceDate) => [elapsed, sinceDate].flatMap((h) => [Math.floor(Math.max(0, h - 0.002)), Math.floor(h + 0.002), Math.round(h)]);
