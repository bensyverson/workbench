# The task: one file that makes four finished Programs a studio

Four finished languages are given to you as packages: `loops` (a step sequencer that plays instruments), `tone` (a synth), `drums` (a drum machine) and `transport` (the beat of a bar and its playhead). Each is a folder beside this file, with its reference in its `README.md`. You write no package: you write the file a person opens to work with them together.

Hand in `workbench.js` and `REPORT.md`.

The studio:

1. A `loops` that plays two `tone`s and one `drums`, with marks for all three, and a `transport` over the same number of beats.
2. Whatever the marks send reaches what they name. A person who later adds a mark for another input should not have to write another line for it to arrive. Two exceptions: the `drums` receives its hits one step late; and what the marks send to the second `tone` goes nowhere, on purpose.
3. The person sets the tempo from the page.
4. The playhead is drawn over the sequencer's marks, on one time axis: its beat 0 on the marks' beat 0, spanning every row. A person can still drag a mark, and can still drag the playhead.
5. The page has two columns. The wide one shows that picture. The narrow one shows the page's controls and its readouts, one at a time.

## The report's headings

1. **Difficulty**: 1 (trivial) to 5 (could not do it), with one sentence why
2. **What I wrote and why**: each line that makes something reach another Program or places something on the page, and why you wrote it that way and not another
3. **Where the pages made me guess**: the sentence or snippet, quoted, and what you guessed
4. **What I wrote as text**: anything you wrote as text because no handle or word fit
5. **What I wanted to write and could not**
6. **Who is in control**: anything that would happen when your file runs that no line of it states, and anything its author could not change by editing one line
