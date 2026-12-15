# Quick Start

The loan explorer answers one question in pictures: what does this loan actually cost? Write a loan as a few numbers and the page works out the whole schedule — the balance curve, the headline, and a year-by-year table. Every number on the page is a line of the Program.

1. [Open the standard loan](wb:open?name=first). $350,000 at 6.5% for 30 years costs $2,212 a month, and $446,405 of interest — more than the loan itself.
2. [Add $500 extra a month](wb:set?path=first.extra&value=500). The curve falls away faster: the loan ends in 213 months, and the interest drops by about $160,000.
3. [Pay biweekly](wb:control?name=biweekly&value=true). Half the monthly amount every two weeks means 26 half-payments — one extra full payment a year.
4. [Set your own payment to $1,500](wb:set?path=first.payment&value=1500). A fixed payment below the interest never pays the loan off: the curve bends up, the table says "never pays off", and the page files a warning.
5. [Open the paid-hard preset](wb:open?name=payoff), or [see the Program](wb:reveal?file=loan-explorer.bench&name=first): every curve point is a line of it.
