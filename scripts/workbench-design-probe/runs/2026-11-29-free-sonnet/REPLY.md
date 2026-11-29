**Difficulty: 2 out of 5.**

**The hardest part** was deciding where connection and sharing belong. Wires are facts about the run, so they sit apart from the layout, but the shared depth knob is half run and half page. I wrote it as one knob listing several targets (`of="lead.depth pad.depth bass.depth"`). That is the shortest thing to write, but the link exists only while that control is on the page, so the player, which has no depth knob, doesn't tie the three depths at all. It also needs an arbitrary rule: when the page opens, the first knob's value overwrites the others, so page layout changes program state. A separate `<link>` declaration would be cleaner, at the cost of one more concept for a small model to get wrong. A close second was space: "fill", "beside" and "under" have to come out right with no CSS, and my rule (panes share the free space, controls take what they need, `grow` overrides) can only be confirmed by building a renderer.

The language is an HTML-like notation with a closed set of 15 elements. Everything is in the working directory:
- `DESIGN.md`: the reference page, including 31 checker rules and their messages.
- `examples/1.bench` to `examples/6.bench`: the six clients. The sixth is a sound-matching lab.
- `REPORT.md`: the seven sections, including the clients the language cannot say.

No reader or checker exists, so the examples haven't been run. A script confirmed only that their tags nest properly (before a last small wording edit to `DESIGN.md`, which didn't touch the examples); everything else I checked by eye.
