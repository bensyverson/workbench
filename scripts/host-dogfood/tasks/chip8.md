# Task: a CHIP-8 machine

Write `chip8.bench`: a Program, and the one game leg of this dogfood. CHIP-8 is a small virtual computer from the 1970s that runs tiny games. A person gives the Program a game file (a "ROM") of their own, and the Program runs it like the machine would.

The machine (state it in your own types; you know it, or work from what you remember of it): 4096 bytes of memory with the ROM loaded at address 512 and a built-in set of hex-digit glyphs below that; sixteen 8-bit registers and one 16-bit index register; a program counter and a call stack; a delay timer and a sound timer that count down at 60 steps a second; a 64 by 32 screen of on-or-off pixels that sprites are drawn onto by exclusive-or; sixteen keys, 0 to F. It executes roughly 500 to 700 instructions a second.

## What the person sees and does

1. **Before they give a ROM**, a clear prompt to give one (by choosing a file or by dropping one onto the page).
2. **After they give one**, the machine starts from address 512 and runs on its own at its clock, with no one pressing anything to make it go. The screen is drawn at a size a person can see, and shows each change as the machine makes it.
3. **The sixteen keys** can be played from the page (a pad of sixteen buttons laid out as on the original's keypad, and the keyboard keys you pick for them, which the view says). A key is held while the person holds it down and released when they let go.
4. **Controls**: pause and resume, step one instruction while paused, reset (the same ROM from the start), and a speed setting for how many instructions a second.
5. **A readout** of the program counter, the index register and the sixteen registers.
6. **The sound timer**: while it is above zero the page shows a "beep" mark (the Program need not make a sound).
7. **A ROM that is too large for memory, or empty**, shows a plain message and does not start. An instruction the machine does not know stops it with a message saying which and where; the person can reset.
8. **A second ROM** replaces the first and starts afresh.

## What it must hold to

- The clock of the machine is the run's own time, not anything a person does; the screen must show the machine as it is after each instant.
- Bytes, addresses and registers are whole numbers of different widths; say so in the types.
- Nothing here is checked by running: you write the Program on paper, the checker finds what it can, and your report is the data. You may leave the less common instructions out only if you say which and why in your report.
