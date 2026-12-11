# Grotesk

A sans-serif drawn from nineteen numbers. Heights, stem, contrast, roundness, width, slant, joins and spacing are lines of the Program, and every letter that depends on a number moves with it.

1. [Open the Regular](wb:open?name=regular). The Text pane sets your words in the face. Under it, Close up draws a few letters big and the Specimen tab draws the whole character set.
2. [Make the stems heavy](wb:set?path=regular.stem&value=140.0). Every letter thickens at once. Or drag the orange dot marked stem.
3. [Raise the x-height](wb:set?path=regular.xHeight&value=600.0): the lowercase grows, the capitals stay.
4. [Cut ink traps](wb:set?path=regular.inkTrap&value=0.3) into every sharp inside corner, and [curve the leg of R](wb:set?path=regular.rLeg&value=.curved). The Controls tab also holds join contrast, how much a bowl or shoulder thins where it meets its stem, and the leg of k.
5. [Set your own words](wb:control?name=sample&value=AVATAR%20caf%C3%A9%3F). A character the face lacks shows as a red box, and the page names it.
6. Click a letter in your text to see it close up. Zoom with + and -, drag to move, Fit to start over; or type a few letters into Close up of.
7. [Turn on the curvature comb](wb:set?path=regular.look.comb&value=true). The strip off each outline is taller and redder where it bends tighter. A magenta ring and step mark a jump in curvature, a red ring a kink; hover for the numbers.
8. [Show the Program](wb:reveal?file=grotesk.bench&name=regular): each `.kern` line is a pair you can change there or in the Kerning tab.
9. The Run pane holds other faces to start from, and saves the whole face as a `.glyphs` file or a specimen as SVG.
