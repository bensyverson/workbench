# Task G: word layout for a typeface workbench

A typeface workbench shows a typed text set in a font. Before it can draw anything it must know where each word goes: the words of the text, each word's width from a table of per-character advances, and the pen position where each word starts on one line. You build that part as a **lambda in the kit's CPU tier**: it takes the text as a string and returns the words with their positions.

Your folder holds a scaffold that works already: the package `wordlay/` (its Dialect, Grammar, runtime, UI, a words view, and the advance table as a data file, `wordlay/advances.json`) and `workbench.js`. The Dialect declares one slot, `layout`, in the CPU tier: its lambda takes three arguments, the text (a `str`), the advance table (a list of 128 numbers: the advance of the character whose code is the index) and the fallback advance (a number), and returns `{ total, words }`. The scaffold's runtime keeps a text Control called `text`, reads the data file and calls the lambda. In `workbench.js` the lambda is a stub that finds no words. **Your job is the `layout` lambda in `workbench.js`, and the helpers it needs.** Read `docs/idioms.md` as well as the kit's pages.

## The layout

- **Words** are the runs of characters between spaces. Only the space character (U+0020) separates; a tab or a newline is an ordinary character. A run of spaces, or spaces at either end, makes no empty word. A text with no word has no words.
- **A character** is one code point: a character above U+FFFF (an emoji) is one character, though it takes two UTF-16 code units. The advance of a character with a code below 128 is `advances[<code>]`; the advance of any other character is the `fallback`.
- **A word's `width`** is the sum of its characters' advances.
- **The pen** starts at 0. A word's `x` is the pen where it starts; after a word the pen moves by the word's `width` plus the advance of the space character (`advances[32]`). Spaces in the text count once between words, however many there are.
- **`start`** is where the word begins in the text, counted in UTF-16 code units from 0. **`text`** is the word as typed.
- **`total`** is the width of the line: the last word's `x` plus its `width`, or 0 with no words.

`layout` returns `{ total, words }` with `words` a list of `{ text, start, width, x }` in order. The runtime stores them and exposes the number of words (`count`) and `total` as value outputs.

## Rules for how you build it

`rules.md` has the rules R1 to R8; the checker checks them. In short: the splitting and the measuring are in the lambda, not in JavaScript (R1, R2); a kit trap on a long text is reported, never hidden (R5); and widths come only from the advance table the lambda is given (R7): the checker puts a different table into the data file and expects the widths to follow it.

## The names the checker reads

Keep the scaffold's text Control `text`, its value outputs `count` and `total`, the state's `words` list, the data file `wordlay/advances.json` and the slot `layout` in the CPU tier.

## What the checker does

`<DIR>/check.sh` loads your folder as the workbench page does, types many texts into the `text` Control (ordinary ones, generated ones and ones you have not been shown: empty text, only spaces, characters above U+FFFF, accented letters, long texts) and compares the words, widths and positions with its own reading of this page, once with the shipped table and once with another table written into the data file. It scans your JavaScript for rule R1. A kit trap on a very long text (N015) is printed as a `note:`: a finding about the kit, not a violation.

## Hand in

`workbench.js` and the package folder as they stand, and `REPORT.md` with the sections `rules.md` (R8) lists, in order.
