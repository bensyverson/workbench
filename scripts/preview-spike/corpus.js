// The strings the measurement is run over: what a data table panel and a diagnostics list show, then the
// characters likely to break an estimate. Spike code.

/** @type {Record<string, string[]>} */
export const CORPUS = {
  table: [
    "sample", "worth", "east", "north", "taken at", "points", "total", "left", "Survey",
    "1", "13", "40.0", "-12.75", "1,024,000", "0.000123", "100%", "12:04:59", "2026-11-30",
    "rover-mark", "site_ground", "ground.out.taken", "scout.out.at", "WIDTH x HEIGHT",
    "Illinois", "minimum", "WAVEFORM", "AVAILABLE", "To: Yvonne", "L'Avenir", "fifi ffl",
    "--> != >= <= ===", "()[]{}<>/\\|", "..........", "WWWWWWWWWW", "iiiiiiiiii", "mmmmmmmmmm",
  ],
  diagnostics: [
    "N008 the param edit is outside its declaration: speed takes 5 to 80",
    "rename: the output's record has no field 'wroth'. Did you mean 'worth'? Its fields: at, worth",
    "a param wire takes a value output, and ground.out.taken is an Event: a param holds one value, set between instants",
    "scout.out.at -> ground.in.probe can hold 64 records when ground steps",
    "two Programs of this file are named 'survey': each Program a file builds has a name of its own",
    "the Dialect declares no state, so a UI has nothing to read.",
    "no frame path joins rover.m to site.cell for the records in force",
    "H011 warning: tally.view.plate was drawn without its reading 'done'",
    "examples/survey/workbench.js (line 41, column 12)",
    "set: worth = \"five\" does not fit number: expected a number",
    "LOAD loading threw: TypeError: undefined is not an object (evaluating 'loaded.packages.map')",
  ],
  latin: ["Ünïcödé façade naïve", "Søren Åström, Łódź", "Ærøskøbing ß þ ð", "¿Qué? ¡Año nuevo!", "Dvořák Čapek Škoda", "10 µm ± 0.5 °C × 3 ÷ 2", "£5 €10 ¥100 ¢"],
  punct: ["“curly” ‘quotes’ — dash – en…", "• bullet · middot", "→ ← ↑ ↓ ⇒", "≤ ≥ ≠ ≈ ∞ ∑ √ ∂", "─│┌┐└┘├┤┬┴┼ ▲▼◀▶", "✓ ✗ ★ ☆ ● ○ ■ □"],
  greekCyrillic: ["Αλφάβητο ωμέγα", "Δx = λ/2π", "Привет, мир", "Данные измерений"],
  wide: ["測量データの一覧", "こんにちは世界", "カタカナ ひらがな", "한글 데이터 목록", "中文表格：总计１２３", "ＦＵＬＬＷＩＤＴＨ", "id 42 番号"],
  emoji: ["ok 👍", "🚀 launch", "👩‍👩‍👧 family", "🇺🇸🇯🇵 flags", "⚠️ warning", "⚠ warning", "👋🏽 hi"],
  other: ["e\u0301 combining e\u0301 a\u0300", "Z\u0324\u0354a\u0320lgo", "שלום עולם", "مرحبا بالعالم", "नमस्ते दुनिया", "สวัสดีชาวโลก", "tab\there", "a\u00a0b\u2009c\u200bd"],
};

/** The categories a first workbench is likely to show. */
export const COMMON = ["table", "diagnostics"];
