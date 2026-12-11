# Growing patterns

Two chemicals, U and V, spread across a 256 by 256 dish and react. The feed rate adds fresh U and the kill rate removes V; small changes to those two numbers give very different patterns. The picture shows V, from none (dark blue) to plenty (pale yellow).

1. [Open the dish](wb:open?name=dish) and watch the five seeds grow. A pattern takes a few thousand iterations to fill the dish.
2. [Switch to mitosis](wb:action?name=mitosis): the dish starts over and spots form that split in two. Coral, Maze, Holes and Waves are buttons in the Run tab, next to the editor.
3. [Raise the kill rate](wb:set?path=dish.kill&value=0.065) while it runs. Growth slows, and the pattern changes from where it is. The Feed and Kill sliders do the same.
4. [Run faster](wb:control?name=speed&value=12) with more iterations per frame. Lower it if the picture stutters.
5. Click or drag on the dish to paint new seeds. [Use a larger brush](wb:control?name=brush&value=12) first if you like.
6. [See the text](wb:reveal?file=reaction.bench&name=dish): the rates and starting seeds are these lines.
