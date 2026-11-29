# The task: a language for the page of a tool

Build, on paper, a small language with the kit for arranging the panels of one screen. You write the Dialect, the Grammar and three Programs; nothing is run.

What a person says with it:

- **Panels.** A screen has named panels. Each is one of a fixed set of kinds (an editor, a picture, a list of problems, a log, a dial) and has a title.
- **Places.** The screen arranges its panels: side by side, one above another, or several sharing one place with one shown at a time. An arrangement may hold arrangements, to any depth a person needs, and each thing in it has a share of the room (a number above zero).

The three Programs:

1. An editor on the left and a picture on the right.
2. The same, with the problems under the editor, sharing their place with the log, and a dial under the picture.
3. A screen nested at least four arrangements deep, using every kind of panel.

Mistakes the language should refuse, each with a message that says what to write: a panel no Program declares; a panel placed twice; a panel placed nowhere; an arrangement holding nothing; a share of zero.
