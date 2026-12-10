# Quick Start

This is a CHIP-8 machine: open a game ROM of your own and play it on its 64 by 32 screen, with the sixteen-key hex pad under your pointer or your keyboard.

1. [Look at the machine](wb:open?name=machine), then press **Open ROM** above the screen, or drop the file on the screen. The game starts at once.
2. Play with the pad, or the keys 1234, QWER, ASDF and ZXCV in the same four-by-four shape. [Show the pad](wb:show?pane=keypad).
3. [Slow it to 300 instructions a second](wb:set?path=machine.speed&value=300) if a game runs too fast. The timers stay at 60 a second.
4. [Try the original style](wb:set?path=machine.style&value=.original) for an old game that misbehaves, and [go back to modern](wb:set?path=machine.style&value=.modern) for most others.
5. Use **Pause** and **Step**, and [watch the registers](wb:show?pane=machine) change one instruction at a time. **Reset** starts the ROM again.
6. Go further: [the two settings are lines of text](wb:reveal?file=chip8.bench&name=machine) that you can edit.
