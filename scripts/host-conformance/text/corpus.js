// The strings the bound is held to, in the classes the bound distinguishes (crates/wb-panel/src/measure.rs: 0.62 em for the
// covered Latin, Greek, Cyrillic and common punctuation, 1 em for wide and unknown, 1.5 em for emoji and pictographs, 2 em for
// the glyphs the face has no shape for, a cell for the marks a font does not compose, 0 for a lone composed mark). A class
// that was found wrong stays in: the corpus is never trimmed to pass.

/** @typedef {{ cls: string, text: string }} Sample */

/** The code points `from..to` that are assigned, printable and unremarkable to a Bench literal, as one-character strings. @param {number} from @param {number} to */
function block(from, to) {
  const out = [];
  for (let cp = from; cp <= to; cp++) {
    const c = String.fromCodePoint(cp);
    if (/^[\p{L}\p{N}\p{P}\p{S}]$/u.test(c) && !/["\\{}]/.test(c)) out.push(c);
  }
  return out;
}

/** Each character on its own, repeated (so a width under 1 px of rounding still shows), class `cls`. @param {string} cls @param {string[]} chars @param {number} [times] */
function each(cls, chars, times = 8) {
  return chars.map((c) => ({ cls, text: c.repeat(times) }));
}

/** Runs of `size` characters of the block, in order. @param {string} cls @param {string[]} chars @param {number} size */
function chunks(cls, chars, size) {
  const out = [];
  for (let i = 0; i < chars.length; i += size) out.push({ cls, text: chars.slice(i, i + size).join("") });
  return out;
}

const ASCII = block(0x21, 0x7e);

/** @returns {Sample[]} */
export function corpus() {
  /** @type {Sample[]} */
  const out = [];
  const add = (/** @type {string} */ cls, /** @type {string[]} */ texts) => out.push(...texts.map((text) => ({ cls, text })));

  add("ascii-text", [
    "The quick brown fox jumps over the lazy dog",
    "Pack my box with five dozen liquor jugs",
    "Sphinx of black quartz, judge my vow",
    "How vexingly quick daft zebras jump",
    "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG",
    "0123456789 0123456789 0123456789",
    "fn step(st: inout State, p: P) -> f64 { return 0.0 }".replace(/[{}]/g, ""),
    "wb run --layouts --size 390x844",
    "x = a[i] + b(j) * c - d / e % f ^ g | h & i",
    "!#$%&'()*+,-./:;<=>?@[]^_`|~",
    "path/to/some/file_name-v1.2.3.bench:12:34",
    "a  b   c    d (runs of spaces)",
  ]);
  add("ascii-widest", ["W".repeat(120), "M".repeat(120), "WMWMWMWMWMWMWMWMWMWMWMWMWMWMWM", "@".repeat(100), "%&@#MW".repeat(20), "m".repeat(120), "w".repeat(120), "0".repeat(120)]);
  add("ascii-narrowest", ["i".repeat(120), "l".repeat(120), "I".repeat(120), "1".repeat(120), "|".repeat(120), ".".repeat(120), ",".repeat(120), "'".repeat(120), "!".repeat(120), "illl1|!.,'".repeat(12)]);
  out.push(...ASCII.map((c) => ({ cls: "ascii-each", text: c.repeat(24) })));

  const latin1 = block(0xa1, 0xff);
  add("latin-text", ["Ünïcödé àéîõü ñ ç ß ø å æ œ", "Zażółć gęślą jaźń", "Crème brûlée, façade, naïve, coöperate", "Ångström Ærø Þorn Ðað", "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞß", "àáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿ", "Ǆǅǆ Ǉǈǉ Ǌǋǌ Ǳǲǳ ƒ Ƣ ƣ ǅ"]);
  out.push(...each("latin-1-each", latin1));
  out.push(...chunks("latin-1-run", latin1, 24));
  out.push(...each("latin-ext-each", block(0x100, 0x24f)));
  out.push(...each("latin-ext-additional", block(0x1e00, 0x1eff)));

  out.push(...each("greek-each", block(0x370, 0x3ff)));
  add("greek-text", ["Η γρήγορη καφέ αλεπού πηδά πάνω από το τεμπέλικο σκυλί", "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ αβγδεζηθικλμνξοπρστυφχψω ς", "ά έ ή ί ό ύ ώ ΐ ΰ"]);
  out.push(...each("cyrillic-each", block(0x400, 0x4ff)));
  add("cyrillic-text", ["Съешь же ещё этих мягких французских булок, да выпей чаю", "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ абвгдежзийклмнопрстуфхцчшщъыьэюя", "Ёё Єє Її Ўў Ђђ Љљ Њњ Џџ"]);

  add("combining", [
    "e\u0301 a\u0300 o\u0302 u\u0308 n\u0303 c\u0327 (decomposed)",
    "e\u0301".repeat(40),
    "a\u0300\u0301\u0302\u0303\u0304\u0305\u0306\u0307 stacked",
    "Z\u0361\u0489a\u0336\u0334l\u0337g\u0338o\u0489",
    "ạ\u0323 ẹ ị ọ ụ (dot below) ệ ậ ộ",
    "Tiếng Việt: nguyễn, người, đường",
    "\u0300\u0301\u0302".repeat(10) + "x",
    "x\u20dd y\u20e3 z\u20de keycap marks",
  ].filter((s) => !/\p{Cc}/u.test(s)));
  for (let cp = 0x300; cp <= 0x36f; cp++) out.push({ cls: "combining-on-base", text: ("e" + String.fromCodePoint(cp)).repeat(8) });

  const hira = block(0x3041, 0x3096), kata = block(0x30a1, 0x30fa), hangul = block(0xac00, 0xac00 + 255);
  add("cjk-text", ["日本語のテキスト、漢字とかな", "中文文本，汉字与标点", "漢字仮名交じり文を表示する", "這是一個測試", "你好，世界", "一二三四五六七八九十百千万", "ＡＢＣＤＥＦＧ １２３ ａｂｃ （全角）"]);
  out.push(...chunks("cjk-run", block(0x4e00, 0x4e00 + 1500), 40).filter((_, i) => i % 5 === 0));
  out.push(...each("cjk-each", block(0x4e00, 0x4e00 + 40).concat(block(0x3400, 0x3420), block(0x20000, 0x20010))));
  out.push(...each("kana-each", hira.concat(kata)));
  add("hangul-text", ["한국어 텍스트 표시", "빠른 갈색 여우가 게으른 개를 뛰어넘는다", "ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ ㅏㅑㅓㅕㅗㅛㅜㅠㅡㅣ"]);
  out.push(...each("hangul-each", hangul.filter((_, i) => i % 3 === 0)));
  out.push(...each("fullwidth-each", block(0xff01, 0xff5e)));
  add("cjk-punctuation", ["、。〃〈〉《》「」『』【】〒〓〔〕〖〗", "「こんにちは」、『世界』。", "！？：；（）［］"]);

  add("emoji", ["😀😃😄😁😆😅😂🤣😊😇", "🎉🎨🚀🔥💡✨⭐❤️👍🙏", "👨‍👩‍👧‍👦 👩‍💻 🧑‍🚀 🏳️‍🌈", "👍🏽👍🏿👋🏻🤝🏼", "🇺🇸🇯🇵🇩🇪🇧🇷🇮🇳", "1️⃣2️⃣3️⃣#️⃣*️⃣", "🐶🐱🐭🐹🐰🦊🐻🐼🐨🐯", "🍎🍌🍇🍓🍒🍑🥝🍍🥥🥑", "⚡☀️☁️⛄☔☕⚽⛵✈️✅❌", "😀".repeat(40), "👨‍👩‍👧‍👦".repeat(10)]);
  out.push(...each("emoji-each", Array.from({ length: 96 }, (_, i) => String.fromCodePoint(0x1f600 + i)), 6));
  out.push(...each("emoji-pictograph-each", Array.from({ length: 64 }, (_, i) => String.fromCodePoint(0x1f300 + i * 4)), 6));
  out.push(...each("emoji-transport-each", Array.from({ length: 48 }, (_, i) => String.fromCodePoint(0x1f680 + i)), 6));
  out.push(...each("emoji-supplemental-each", Array.from({ length: 64 }, (_, i) => String.fromCodePoint(0x1f900 + i)), 6));

  add("box-and-blocks", ["┌──────┬──────┐ │ cell │ cell │ ├──────┼──────┤ └──────┴──────┘", "╔════╦════╗ ║ a  ║ b  ║ ╚════╩════╝", "█▓▒░▀▄▌▐▖▗▘▙▚▛▜▝▞▟", "─".repeat(100), "│".repeat(60), "▁▂▃▄▅▆▇█ sparkline ▁▃▅▇"]);
  out.push(...each("box-drawing-each", block(0x2500, 0x257f)));
  out.push(...each("block-elements-each", block(0x2580, 0x259f)));
  out.push(...each("braille-each", block(0x2800, 0x28ff).filter((_, i) => i % 4 === 0)));
  out.push(...each("arrows-each", block(0x2190, 0x21ff)));
  out.push(...each("supplemental-arrows-each", block(0x2900, 0x297f)));
  out.push(...each("math-each", block(0x2200, 0x22ff)));
  out.push(...each("punctuation-each", block(0x2010, 0x205e)));
  out.push(...each("currency-each", block(0x20a0, 0x20bf)));
  out.push(...each("letterlike-each", block(0x2100, 0x214f)));
  out.push(...each("number-forms-each", block(0x2150, 0x218f)));
  out.push(...each("misc-technical-each", block(0x2300, 0x23ff)));
  out.push(...each("geometric-each", block(0x25a0, 0x25ff)));
  out.push(...each("misc-symbols-each", block(0x2600, 0x26ff)));
  out.push(...each("dingbats-each", block(0x2700, 0x27bf)));
  add("symbols-text", ["→ ← ↑ ↓ ↔ ⇒ ⇐ ⇔ ↦", "∑ ∫ ∂ ∇ √ ∞ ≈ ≠ ≤ ≥ ± × ÷ ∈ ∉ ∪ ∩ ⊂ ⊃", "€ £ ¥ ¢ ₹ ₽ ₩ ₪ ฿", "• · … — – “ ” ‘ ’ « » ‹ › † ‡ § ¶ © ® ™ ° µ", "✓ ✗ ✔ ✘ ★ ☆ ♠ ♥ ♦ ♣ ☀ ☁ ☂ ☃ ☎ ✉ ✂", "⌘ ⌥ ⇧ ⌃ ⏎ ⌫ ⎋ ⇥ ⏏", "▶ ◀ ▲ ▼ ● ○ ◆ ◇ ■ □ ▪ ▫"]);

  // Scripts the bound lists as unmeasured (right to left, Indic, Thai): their widths are a guess and the corpus says by how much.
  add("unmeasured-scripts", ["שלום עולם", "مرحبا بالعالم", "สวัสดีชาวโลก", "नमस्ते दुनिया", "வணக்கம் உலகம்", "ሰላም ልዑል", "გამარჯობა მსოფლიო", "Բարեւ աշխարհ"]);
  out.push(...each("hebrew-each", block(0x5d0, 0x5ea)));
  out.push(...each("arabic-each", block(0x621, 0x64a)));
  out.push(...each("thai-each", block(0xe01, 0xe3a)));
  out.push(...each("devanagari-each", block(0x905, 0x939)));
  return out.filter((s) => s.text.length > 0);
}

/** The corpus with the strings a Bench literal cannot hold or that repeat left out, each once, in order. @returns {Sample[]} */
export function usable() {
  const seen = new Set();
  return corpus().filter((s) => {
    if (seen.has(s.text) || /["\\{}]|\p{Cc}/u.test(s.text) || /^\s|\s$/u.test(s.text)) return false;
    seen.add(s.text);
    return true;
  });
}

/** The class names in the corpus's order, each once. @param {readonly Sample[]} samples */
export function classes(samples) {
  return [...new Set(samples.map((s) => s.cls))];
}

/** The classes grouped for the table: `ascii-each` and `ascii-text` are both "ascii", `greek-each` and `greek-text` "greek". @param {string} cls */
export function family(cls) {
  return cls.replace(/-(each|text|run)$/, "");
}
