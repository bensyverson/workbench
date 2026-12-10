# Task: a habit tracker

Write `habit.bench`: a Program, not a game. A person keeps a short list of habits (a few words each) and checks each one off on the days they did it. Their list and every check is still there the next time they open the page, days later.

## What the person sees and does

1. **A list of habits.** The person adds a habit by typing its name, and removes one. A name may not be empty or repeat another.
2. **A week.** For each habit, a row of the last seven days, today at the right end, each day showing the weekday and the date, each with a check the person can switch on or off. They may fix a day within those seven; a day not yet come cannot be checked.
3. **Today is found from the clock.** The person never types the date. The Program reads the day from the clock of the place it runs; the weekday and date shown, and which cell is "today", follow it.
4. **Streaks.** Beside each habit, its current streak (how many days in a row, ending today or, if today is not yet checked, ending yesterday) and its longest streak ever.
5. **Kept between visits.** Closing the page and coming back, even a week later, shows the same habits and checks, and the week now ends at the new today.
6. **Noticing a new day.** If the page stays open past midnight, the week moves on by itself to the new today, with today's cells empty, without the person doing anything. Say how, in a line of the view or the report, the person can tell it moved.
7. **A first visit**, with nothing kept yet, shows an empty list and says how to begin.

## What it must hold to

- Dates are real calendar dates: months of different lengths, years, and the turn of a year count for the streaks.
- Counts and positions are whole numbers; say so in the types.
- Nothing here is checked by running: you write the Program on paper, the checker finds what it can, and your report is the data.
