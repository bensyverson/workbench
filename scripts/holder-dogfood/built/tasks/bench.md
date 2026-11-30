# The task: three files that make other people's Programs run together

Three finished languages are given to you as packages: `loops/` (a step sequencer that plays instruments), `tone/` (a synth) and `drums/` (a drum machine). Each folder's `README.md` says what it is. You write no package and change none of them: you write the files a person opens to hear them together. In each file, every Program is a part of the whole, and what one part sends reaches what another part takes.

The three files:

1. `play1.js`: a `loops` that plays one `tone` and one `drums`, with marks for both, and both receive what its marks send.
2. `play2.js`: a `loops` that plays two `tone`s and one `drums`. Everything is delivered as the marks say, except that the `drums` receives its hits one step late.
3. `play3.js`: a `loops` that plays two `tone`s and one `drums`, and a third `tone` that the `loops` does not play. What the marks send to the first `tone` goes to the third `tone` instead; what they send to the second `tone` is left undelivered on purpose; the `drums` receives its hits as the marks say.

A person who opens one of these files should be able to tell what reaches what, and to change one delivery without changing the others.

Leave what a screen shows out.

Try each of these mistakes in a file of your own, and report what the kit said and whether it said what to write: a delivery from something a part does not send, or to something a part does not take; a delivery whose two ends do not fit; something delivered to a part the file does not hold; one thing a part takes fed by two deliveries; and something a `loops` says it sends that no line of the file delivers, when the person did not say to leave it.
