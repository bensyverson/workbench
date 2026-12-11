# Data desk

A coffee roaster's two years of wholesale orders, cleaned, joined to its shops and charted. Every step is a line of the Program, and every number on screen comes from those lines.

1. [Open the roaster's Program](wb:open?name=roastery) and read the dashboard. Click any bar, legend entry or table cell to look at only those orders, and click the blue chip to come back.
2. [Call only orders of 20 bags or more wholesale](wb:set?path=roastery.spread%5B0%5D.cut&value=20.0). The takings, charts and customers all follow. Or drag the red handle on the order-size chart.
3. [Show the Program](wb:reveal?file=roastery.bench&name=roastery): the tables are built step by step, and the Steps pane says how many rows each step left.
4. Bring your own export: press **Open a CSV**, or drop a file on the charts. It replaces the source whose columns it has.
