// Glyphs.app names for the characters the face covers (the .glyphs export uses them); any other character is its own name.
export function nameOf(ch) {
  return ch === " " ? "space" : ch === "." ? "period" : ch === "," ? "comma" : ch === "-" ? "hyphen"
    : ch === ":" ? "colon" : ch === "!" ? "exclam" : ch === "'" ? "quotesingle"
    : ch === "0" ? "zero" : ch === "1" ? "one" : ch === "2" ? "two" : ch === "3" ? "three" : ch === "4" ? "four"
    : ch === "5" ? "five" : ch === "6" ? "six" : ch === "7" ? "seven" : ch === "8" ? "eight" : ch === "9" ? "nine"
    : ch;
}
