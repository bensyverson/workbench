**Difficulty: 2 out of 5.**

The hardest part was getting refusals to say what to write, close to the mistake. The kit's named recursive shapes and `ref(…, { use: "once" })` handled nesting to any depth and the one-box-per-story rule with almost no code of mine. But errors inside the nested layout all land on the line of `.fill(`, so the writer has to follow a path like `key 'down', item 2` by hand. A margin below zero gets the generic fix line "pass a value of the shape the slot declares". I kept the kit's number bounds rather than replace them with my own checks, and reported both as gaps.

All six examples pass `check.sh`, and I tried the required mistakes one by one to confirm each is refused. The sixth sheet fits only partly: a dashed tear line and a picture are left in a `// REFUSED:` comment. `REPORT.md` has the full list of refusals and gaps.
