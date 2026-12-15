# Quick Start

DMG is a workbench for small games under a handheld console's limits: a screen of 160 by 144 pixels in four shades and at most 40 sprites. A game is one chain of pictures drawn as rows of text and rules that turn this frame's world into the next. This folder holds two, whack-a-mole (`mole.bench`) and Coil, a snake (`snake.bench`); the steps below work in whichever you opened.

1. [Start the game](wb:open?name=game). Whack-a-mole: the arrows move the cursor over nine holes, X (or the A button under the screen) whacks a mole, and five misses end it. Coil: the arrows steer, the berry grows the snake, and the wall or its own body ends it. Enter plays again.
2. [Press up](wb:control?name=pad&press=up). The cursor climbs a hole, or Coil's head turns north on its next step. The keys and the buttons under the screen are the same Control.
3. [Let the bot play](wb:control?name=auto&value=true) and watch it hold the buttons for you. Switch it off to take over.
4. [Switch the four shades to amber](wb:control?name=palette&value=.amber). The picture is the same four numbers, `0` lightest to `3` darkest, in other inks.
5. [Deal a different game](wb:set?path=game.seed&value=21). The seed picks the random numbers: where the moles rise, where the berry lands. One Undo puts the 7 back.
6. [Read the package that runs it](wb:reveal?file=dmg/dmg.bench&find=pub%20ui%20Dmg). The screen is drawn from your game's text and this builder, and nothing else: the game's own file, in the Editor's picker, is its chain of `.art`, `.var` and rule lines.
7. Go further. [Ask why a scan line shows only ten sprites](wb:ask?q=Why%20can%20a%20scan%20line%20show%20only%2010%20sprites%3F) and read the answer beside the budget line the game prints.
