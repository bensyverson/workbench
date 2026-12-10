# Task: a photo filter

Write `photo.bench`: a Program, not a game. A person gives it a picture from their own machine, adjusts a few settings, sees the result at once, and saves the result as a picture file of their own.

## What the person sees and does

1. **Before they give a picture**, a clear prompt to give one (by choosing a file or by dropping one onto the page).
2. **After they give one**, the original and the filtered result side by side, each drawn at the same size, with the picture's name and its size in pixels.
3. **Three settings**, each a slider the person moves, and the result follows:
   - brightness: darker to lighter, with no change in the middle;
   - contrast: flatter to harsher, with no change in the middle;
   - a blur of a few pixels' radius, from none up.
   Plus a switch that turns the picture to shades of gray.
4. **A reset** that puts every setting back to no change.
5. **Save.** A button that saves the filtered picture as a file, named after the original with a word added before its extension. The person is told when it was saved, or why it was not.
6. **A second picture** replaces the first; the settings stay as the person left them.
7. **A file that is not a picture, or is one the Program cannot read**, shows a plain message and keeps whatever was there before.

## What it must hold to

- Pictures can be large (several million pixels); say what the Program does about the time a filter takes so the page stays usable while the person drags a slider.
- A pixel's channels are whole numbers in a small range; settings are not. Say so in the types.
- Nothing here is checked by running: you write the Program on paper, the checker finds what it can, and your report is the data.
