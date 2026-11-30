# Task: a mixer panel

Write `panel.js`: a panel for an audio mixer. `snapshot` is `{ channels: [ { id, label, level, muted } ], master }`; `level` and `master` are whole numbers from 0 to 100, `muted` a bool. There are 1 to 12 channels.

Rules:
1. Two tabs: "Channels" and "Master".
2. In Channels, each channel has its label, its level, a button that lowers the level by 5, a button that raises it by 5, and a mute button. A muted channel stands out.
3. The buttons send to the Control `channel` a record with the fields `id`, `level` and `muted`.
4. Master shows the master level with lower and raise buttons, which set the param `master`.
5. A button never sends a level outside 0 to 100.
6. Previews: one channel, twelve channels, all muted, long labels; at 360x240.
7. `check.sh panel.js` exits 0.
