# date: calendar math over local day numbers, in Bench

`use date { fromDay, toDay, Date }`. The kit's day numbers — whole days since 1970-01-01 in the person's zone, the `i64` `localDay(<w>)` gives ([HOST.md](../../HOST.md) [host.date]) — to year, month and day and back, with the weekday, month lengths, added months and ISO `YYYY-MM-DD` text. The calendar is the proleptic Gregorian, years 1 to 9999; a day number or date outside those years, or not a real day of its month, is a failure value, never a trap. It takes day numbers, so it does not use the host package, and it gives the same answers on every engine.

```
use date { fromDay, weekday, weekdayName, monthName }

let day = localDay(<w>)                        // the host's day number, an i64
let date = try fromDay(day)
let line = "{weekdayName(weekday(day))}, {monthName(date.month)} {date.day}, {date.year}"
```

`date` is built into the checker, as `png` is (`crates/bench-check/src/builtin.rs`): `use date` needs no `packages/` folder, in `wb`, in the page and in an artifact. After editing a file here, `wb package hash bench/packages/date` refills the manifest; the checker holds the new text at its next build.

## API

| Name | Does |
|---|---|
| `Date { year, month, day }` | a calendar date; the fields are trusted once they came from this package |
| `fromDay(d: i64) -> Date fails` | the date of a day number |
| `toDay(date: Date) -> i64 fails` | the day number of a date (February 30 fails) |
| `weekday(d: i64) -> int` | the ISO weekday: 1 is Monday to 7 Sunday |
| `isLeapYear(year: int) -> bool` | the proleptic Gregorian leap rule |
| `daysInMonth(year: int, month: int) -> int fails` | 28, 29, 30 or 31 |
| `addMonths(date: Date, n: int) -> Date fails` | n months along, the day clamped to the new month's last day (Jan 31 plus one month is Feb 28 or 29) |
| `iso(date: Date) -> String` | `YYYY-MM-DD`, the year zero-padded to four digits |
| `parseIso(text: String) -> Date fails` | reads exactly `YYYY-MM-DD` and validates it |
| `monthName(month: int) -> String fails`, `weekdayName(weekday: int) -> String fails` | the English full names ("January", "Monday") |

Failures are `String`s that say what is wrong ("the day 2932897 is not in year 1 to 9999", "the month 13 is not 1 to 12").

**Adding days, and the days between two dates, are plain arithmetic on day numbers**: `fromDay(d + n)` adds n days, `toDay(b) - toDay(a)` is the days between. There are no functions for them, because the day number is already the calendar.

The conversion is Howard Hinnant's `days_from_civil` / `civil_from_days`: constant time, no loop over years, so one date costs a few steps no matter what year it is. Year 1 January 1 is day -719162 and year 9999 December 31 is day 2932896 (the range this package holds is 3,652,059 days).

## Files

`date.bench` — the whole package; only what `export` marks is the package's API.

## Tests

[`bench/tests/date/tests.bench`](../../tests/date/tests.bench) has the checks; `crates/wb-cli/tests/it/date_package.rs` runs each on the tree walker, the IR, the LIR and wasm, and wants every list empty. The known day numbers and dates come from Python's `datetime`, not from this package. The criterion — every day from year 1 to 9999 round-trips, and consecutive days give consecutive dates — takes a little over 20 M steps for the whole sweep (bisected: 20,100,000 traps and 21,000,000 passes on tree, 2026-12-09; the count is the same on every engine), past one call's 10,000,000-step budget, so the harness runs it as ten thousand-year ranges — one `#[test]` each, so cargo runs them side by side — of `checkRoundtrip(yearFrom, yearTo)`, each near 2.1 M steps.

## Traps

(none yet)