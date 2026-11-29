# The task: a language for a printed sheet, built with the kit

## Background

A print shop lays out single sheets: flyers, menus, forms, labels. A person describes a sheet in a small language and a separate program, which you do not write, draws it. You build the language: its Dialect, its Grammar and six sheets written in it. The files are named `client.dialect.js` and `client.grammar.js`, as `rules.md` says, whatever your language is called.

What a person says with it:

- **The sheet** has a size in millimeters.
- **Styles.** A named style gives a typeface family, a size in points and a weight. Text is set in a style.
- **Stories.** A named story is a piece of running text. A story is poured into exactly one box; a story that is poured nowhere, or into two boxes, is a mistake.
- **Boxes.** The sheet is filled by boxes. A box holds other boxes, laid across or down, to any depth a person needs; or it holds one story; or a rule (a line) of a thickness; or nothing, as a spacer. Each box inside another has a share of its parent's room (a number above zero). A box may have a margin in millimeters, zero or more.

The language declares no lambdas and runs nothing: a sheet is data that is checked.

## The six sheets

1. A flyer: a headline box above a body box.
2. A menu: a title, then three columns each holding one story, with a thin rule under the title.
3. A form: rows of a label beside a blank spacer, eight rows, and a footer.
4. A label sheet: a grid three across and four down, each cell holding a small box with a margin and the same two-line layout inside. A story still goes in exactly one box, so say what you did about the repeated text.
5. A newsletter page nested at least five boxes deep, with at least four styles and six stories.
6. A sheet of your own that shows something the first five do not, and one thing your language cannot say.

## Mistakes to refuse

Each with a message that says what to write, and placed as near the mistake as the kit lets you: a style or story that is not declared; a story poured into two boxes; a story poured nowhere; a box that holds both a story and boxes; a row or column holding nothing; a share of zero or less; a margin below zero; a point size of zero or less.
