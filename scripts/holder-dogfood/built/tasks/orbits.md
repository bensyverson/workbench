# The task: a language of orbits that play other people's instruments

Build a small language with the kit, as a package. A Program in it has circles that turn, and each time a marker on a circle passes the top it plays something on an instrument. The instruments are Programs of other languages, and not all of one language. You write the package (its Dialect, Grammar and runtime) and three files that run.

What a person says with it:

- **Instruments.** A Program names the instruments it plays: one or more, each a Program of another language (the two you are given, or any other built with the kit that takes events). Nothing limits how many.
- **Orbits.** A named circle with a radius and a period in beats. You choose how long a beat is.
- **Markers.** A marker sits on an orbit at an angle. When it passes the top it plays one thing on one instrument: the person says which instrument, which of the things that instrument can be told to do, and with what values. Several markers may play the same thing on the same instrument.

You are given two instrument languages as packages, `tone/` and `drums/`; each folder's `README.md` says what it is. Don't change them.

The three files, each one a person opens to hear it, which plays what the markers say:

1. `play1.js`: orbits with one `tone`: two orbits, three markers.
2. `play2.js`: orbits whose markers play a `tone` and a `drums` (notes on the one, kicks and snares on the other), and both are heard doing what the markers say.
3. `play3.js`: as 2, with a second `tone`, so the markers play three instruments. Everything arrives as the markers say, except that what is played on the `drums` arrives one step late.

Leave what a screen shows out.

Mistakes to refuse or report, each with a message that says what to write: a marker on an orbit the Program does not declare; a marker that plays an instrument the Program does not name; a thing the instrument cannot be told to do; a value the instrument does not take for it, or a needed one left out; an orbit with no marker; a period of zero; and, in a file a person opens, something a marker plays that reaches no instrument.
