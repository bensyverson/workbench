# Task: a job queue panel

Write `panel.js`: a panel for a queue of background jobs. `snapshot` is `{ jobs: [ { id, title, owner, state, done, total, log } ], paused }`. `state` is one of "waiting", "running", "failed", "finished"; `done` and `total` are whole numbers with `total` at least 1; `log` is the last log line, possibly long; `paused` is a bool. There are 0 to 100 jobs.

Rules:
1. A heading with the number of jobs running and failed, and a button that sets the param `paused` to the opposite.
2. Two tabs: "Queue" and "Failed" (only the failed jobs).
3. Each job shows its title, owner, state, a progress bar, and at most two lines of its log.
4. A retry button on a failed job sends the Control `job` the field `id`; it cannot be pressed while the queue is paused.
5. A failed job stands out.
6. The lists scroll; the heading stays.
7. Previews: empty, a few jobs, 100 jobs, long titles and logs, paused; at 400x300, and one at 260x300.
8. `check.sh panel.js` exits 0.
