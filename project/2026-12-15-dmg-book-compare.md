# DMG in Bench: the book and the page, against the original

*2026-12-15 · finding · leaf `8xxAKF`. Both shots are 1400x900, headless WebKit (`sleepy shot --size 1400x900`), the new one after a click on the Quick Start's bot link so the game is running.*

| | |
|---|---|
| Original ([the JavaScript workbench](2026-11-23-dmg-workbench.html)) | ![the original](2026-12-15-dmg-book-old.png) |
| New (`wb bundle examples/dmg/mole.bench`, the Rust page) | ![the new page](2026-12-15-dmg-book-new.png) |

## What differs, and why

Reasons are the [plan's kept and cut table](2026-12-14-dmg-in-bench-plan.md).

| Original | New | Why |
|---|---|---|
| Code, Agent, Notes, Reference tabs; the tinted-digit art editor | the kit's Editor, Book and Run tabs; art is plain rows of digits | kept: edit beside the screen. The editor's tint is cut; the kit's Editor has none |
| 22 presets, with notes | two games, `mole.bench` and `snake.bench` (Coil), and a seven-step Quick Start | the plan's "three games and a short book". Coil is the second game; the third is not written |
| Own Run, Pause, Step, speed 1x to 4x, restart buttons | the timeline's pause, step and scrub (the Timeline tab) | cut; the timeline covers it. Slow motion (0.25x) is lost |
| Stage with Palette tabs (DMG, Pocket, Kiln, Backlit) | the palette as a `Controls` choice (green, gray, amber), written back into the text as `.palette(...)` | kept the palette: three inks instead of four |
| Overlays (grid, boxes, lines) and Scale (Fit, 1x to 4x) | none; the screen fits its pane and stays crisp | cut; scale is the pane's |
| World panel (live attributes), Events, console | none | cut; `wb run`'s `expect state=` and the debugger read the world |
| Pad and keys hint | the `Pad` pane (arrows, A, B, Start) and the keys | kept |
| Params: live and build-time sliders (spawn, linger, time) | a seed written into the text; numbers in the rules are edited in the text | cut: "the separate live and build-time kinds". A `param` slider for the moles' speed was not added: the leaf is the book, and `mole.bench` is another agent's |
| Frame panel: OAM, worst line, lines dropped | the game prints the same as a `budget` line from the package (`busiest`, `dropped`); no panel in the page yet | kept in the package, not placed in the page layout |
| Graph, IR, C, Budget, Tiles tabs | none | cut ("a picture of what calls what", "reading C in the page": `wb export c` writes it) |
| Sound toggle and beeps | none | open decision in the plan; another leaf (audio) owns it |
| Agent tab with one `eval` tool | the kit's Ask | the kit's |
| Theme toggle, Layout menu | the kit's dock (Views menu) and theme | cut |

## What the page gained

- The game is Bench, so it is checked: `wb bench check examples/dmg/mole.bench --deny-warnings` holds the art's row widths, the sprite count and the names.
- A book beside the screen whose links act on it (play, switch the palette, change the seed, open the package's source).
- Run in a headless session: `wb run --book` plays the book's links and `wb run --layouts --size 1400x900` lays out the page; the shipped `.wbrun` scripts check the rules.

## Findings

- **The screen needed a frame to fill its pane.** `image(160, 144, ...)` alone draws at its own size, 160 pixels in a 533-wide pane. The package's `screen` view is now `@ lcd` (a frame of 160 by 144 dots, as `chip8` does), so it scales crisply. The pane is still capped near 260 px tall at 1400x900: the pane's box, not the frame, so the picture is 288 by 260 px against the original's 360 by 330.
- **One book serves both games, so its links name nothing of either file.** `book/` sits beside the entry file, both games are in `examples/dmg/`, and the check runs the book on each. A `reveal` of `mole.bench` is M002 under `snake.bench`, and `edit` has the same problem; `wb:set?path=game.seed` and the Controls work in both. The Quick Start therefore tunes the seed and the palette, not the timing numbers in the rules. A per-game book needs the games in folders of their own.
- **The screen's colors differ.** The original's DMG palette is yellow-green; Bench's green is lighter. The palette tabs are the dmg package's `.palette`.
