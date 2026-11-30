# Task: a greenhouse climate panel

Write `panel.js`: a panel for a greenhouse. `snapshot` is `{ zones: [ { id, name, temp, humidity, target, fan, alarm } ] , selected }`. `temp` and `target` are numbers from 0 to 50 (degrees), `humidity` is 0 to 100, `fan` and `alarm` are bools, `selected` is a zone id or `""`. There are 0 to 40 zones, and a name may be 60 characters.

Rules:
1. A table of zones with name, temperature, humidity and a bar showing humidity, columns lined up. A zone in alarm stands out as a whole row.
2. Pressing anywhere on a row sends the action `select` with the zone's id.
3. The selected zone has a detail area below the table: a slider that sets its `target` through the Control `zone` (record fields `id` and `target`), and a button that sends the Control `zone` the fields `id` and `fan` to switch the fan. The fan button cannot be pressed while the zone is in alarm.
4. The table scrolls; the detail area stays in sight.
5. No zones: say so.
6. A long name is cut to one line, on purpose.
7. Previews: none, three zones, forty zones with one selected, long names, one narrow at 240x300; the others at 400x300.
8. `check.sh panel.js` exits 0.
