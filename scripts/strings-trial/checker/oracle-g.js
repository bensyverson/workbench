// The checker's own definition of task G's layout, in plain JavaScript. docs/g/task.md states the same in words.
// Words are runs of characters between U+0020 spaces (no empty words); a character is one code point, so a character
// above U+FFFF is one character of the fallback advance; a character below 128 has its table advance, any other the
// fallback. A word's x is the pen when it starts, the pen advancing by each word's width plus the space's advance.

/**
 * @param {string} text @param {number[]} advances 128 numbers @param {number} fallback
 * @returns {{ total: number, words: Array<{ text: string, start: number, width: number, x: number }> }}
 */
export function oracleG(text, advances, fallback) {
  const space = advances[32] ?? 0;
  /** @type {Array<{ text: string, start: number, width: number, x: number }>} */
  const words = [];
  let pen = 0;
  let end = 0;
  let i = 0;
  while (i < text.length) {
    if (text[i] === " ") { i++; continue; }
    const start = i;
    let width = 0;
    while (i < text.length && text[i] !== " ") {
      const cp = text.codePointAt(i) ?? 0;
      width += cp < 128 ? (advances[cp] ?? 0) : fallback;
      i += cp > 0xffff ? 2 : 1;
    }
    words.push({ text: text.slice(start, i), start, width, x: pen });
    end = pen + width;
    pen += width + space;
  }
  return { total: end, words };
}
