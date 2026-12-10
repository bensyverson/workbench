# Task: an explorer for the person's own CSV file

Write `csv.bench`: a Program, not a game. A person has a comma-separated file of their own (a header row, then one row per record; some columns are numbers, some are words) and wants to look into it. The file is theirs: they choose it from their machine or drop it onto the page, and your Program never has it until they do. It may be far larger than fits in one view, so the view shows a part of it at a time and the person moves through the rest.

## What the person sees and does

1. **Before they give a file**, a clear prompt to give one, and nothing else pretending to be data.
2. **After they give one**, its name, how many data rows it has, and its column names.
3. **A table** of the rows, with the column names as its head. It shows one screenful of rows at a time; the person moves forward and back through the whole file, and the view says which rows (by number) it is showing.
4. **Sort and filter.** The person picks a column and a direction and the table is sorted by it (numbers as numbers, not as text). The person can also type some text and see only the rows whose cell in a column they pick contains it.
5. **A summary per numeric column**: how many values, the least, the greatest, the mean. A column with words in it gets no summary. A cell that is empty or is not a number is left out of its column's figures, and the view says how many were left out.
6. **A second file** replaces the first; nothing of the first is left on the page.
7. A file the Program cannot make sense of (empty, no header row, a row with the wrong number of cells) shows a plain message saying what is wrong and does not break the table.

## What it must hold to

- The file may be many times larger than a view and larger than a few thousand rows; the Program must not need every row on screen, and must say what it does when the file is bigger than it will read.
- Numbers in the file are decimals, and the row count is a whole number. Say so in the types.
- Nothing here is checked by running: you write the Program on paper, the checker finds what it can, and your report is the data.
