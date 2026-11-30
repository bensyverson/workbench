# Task: a stock list panel

Write `panel.js`: a panel for a small warehouse. `snapshot` is `{ items: [ { id, name, shelf, count, reorderAt } ] }`; `id`, `name` and `shelf` are strings, `count` and `reorderAt` are whole numbers. The list may be empty or hold 200 items, and a name may be 80 characters.

Rules:
1. A heading says how many items there are and how many are low (count below reorderAt).
2. One line per item with its name, shelf and count, the columns lined up. Low items stand out.
3. Pressing an item sends the action `open` with its id.
4. The list scrolls; the heading stays.
5. An empty list says so.
6. Previews: empty, a few items, 200 items, long names; each at 360x240, and one narrow at 220x240.
7. `check.sh panel.js` exits 0.
