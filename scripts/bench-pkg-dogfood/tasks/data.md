# Package task: the data workbench, with two library packages

Define the language of a data workbench as a Bench module, `data.bench`, and write one Program in it, `sales.bench`. Both go in your folder, which is the package: it already holds `data/sales.csv` and, under `packages/`, the two library packages you use.

## What the workbench is

A data workbench loads tables from CSV files and builds new tables from them, step by step: computing new columns, keeping some rows, grouping rows and summing them, sorting. Charts draw a table. A Program is one analysis. A person changes its params with sliders while it runs, and every table is computed again.

The point of this task is that **the Program decides the types**: which columns each table has, and what type each column's cells are. A lambda that reads a column must get that column's type, with no string standing for a column.

## What a Program declares

- **Sources**, at least one, each with a name: the CSV file it reads, and the columns it uses from that file, each declared as a number column, a text column or a flag column (cells `true` or `false`). The package's CSV files are `data/*.csv`; a Program picks one by its file name without `.csv`.
- **Params**, any number: numbers a person changes with a slider, each with a range.
- **Tables**, any number, each with a name: the source or table it starts from, then its steps, **in the order written** (the order matters: a filter before a derive differs from one after it):
  - **derive:** a new column, computed from each row by a lambda; the column's type is what the lambda gives (a number, a text or a flag).
  - **filter:** keep the rows a lambda accepts.
  - **group:** the columns to group by (one or more, of any type), and the new columns, each computed from a group by a lambda. After it, the table has only the group columns and the new ones. A group offers its row count, and the sum, mean, min and max of a number column.
  - **sort:** by one column, of any type, ascending or descending; rows with an empty cell go last.
  - **limit:** keep the first n rows.
- **Charts**, any number, each with a name: the table it draws, a mark (line, bar or point), an x column, a y column (a number column), and optionally a color column.

A column keeps its name from table to table: a table that starts from another has its columns. Two tables may each declare a column with the same name, if both give it the same type.

**A cell may be empty**: an empty CSV cell, or a number cell that does not read as a number. The sum of a column with no numbers is 0; its mean, min and max are empty.

## What the check refuses or warns about

Beyond what the types refuse:
- **Error:** a source's column that is not in its CSV file's header row, at that column, listing the header's names.
- **Error:** a step that reads a column the table does not have at that step (a column made later, or dropped by a group before it), at that step, naming the column and listing the columns the table has there.
- **Error:** a chart's column that its table does not have at its end, at that chart.
- **Error:** tables that start from each other in a cycle, at each table in the cycle.
- **Warning:** a table that no chart draws and no table starts from.

## The two library packages

They are in your folder under `packages/csv/` and `packages/stats/`; `use` them by their names, `csv` and `stats`, and don't change them. You may read them. Their exports, in full:

- **package `csv`:** `export type Row = [String]`; `export fn parseCsv(text: String) -> [Row]` (the rows of a CSV text, the header row first; quoted cells are read); `export fn count(rows: [Row]) -> int`.
- **package `stats`:** `export fn sum(xs: [f64]) -> f64` (0 when empty); `export fn mean(xs: [f64]) -> f64?`, `export fn min(xs: [f64]) -> f64?` and `export fn max(xs: [f64]) -> f64?` (`none` when empty); `export fn count(xs: [f64]) -> int`.

Use `stats` for a group's sum, mean, min and max. Your module may well declare names these clash with (a row type of your own, say), and `min` and `max` share their names with the core's.

## What runs

- **The clock:** it steps only when an input arrives or a param changes.
- **The state** holds every table's rows, computed from the sources and the params' values now, and which row a person picked, if any. Compute the tables in `init`, and again in each step.
- **One event input, `pick`:** a person clicked a row in a table's view: which table, and the row's index. At most 4 arrive per step; the latest wins.
- **One value output, `picked`:** the picked row's cells as text, joined with `" | "`, or empty text when nothing is picked.
- **The text:** for each table, its name, its row count and its first 5 rows, one per line, cells joined with `" | "` (an empty cell as `-`).

## The Program: `sales.bench`

An analysis named `sales`. One source, `orders`, from the file `sales`: text columns `date` and `region`, number columns `units` and `price`, and a flag column `returned`. One param, `minUnits`, 0 to 500, starting at 50.

Table `big` starts from `orders`: keep rows with at least `minUnits` units; drop returned rows; derive `revenue`, units times price; derive `month`, the first 7 characters of `date`.

Table `monthly` starts from `big`: group by `month` and `region`, making `revenue` (the sum of `revenue`), `orders` (the row count) and `avgPrice` (the mean of `price`); sort by `revenue`, descending; keep the first 24 rows.

Chart `trend` draws `monthly`: a line, x `month`, y `revenue`, colored by `region`.

## Programs the check must refuse

Write one more Program per check rule above, each in its own file named `broken-<what>.bench`, that the check (or the checker) must refuse or warn about: `broken-header.bench`, `broken-step.bench`, `broken-chart.bench`, `broken-cycle.bench` and `broken-unused.bench` (the warning).
