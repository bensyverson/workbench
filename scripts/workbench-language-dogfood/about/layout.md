Sets pages of text in typefaces written in another language. `import { layout } from "layout"`.

A Program: `layout("<name>").face(<a face's Program>).page({ width: <millimeters>, height: <millimeters> }).text({ role: "<a face's name in this file>", words: "<words>" })`, with one `.face` per typeface it sets in. It holds its faces and runs none of them: the measurements it sets lines by arrive on its inputs.

Its `sheet` frame spans one page. Its `pages` view draws the pages it has set.
