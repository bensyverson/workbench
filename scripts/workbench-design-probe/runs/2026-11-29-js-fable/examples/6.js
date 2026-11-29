// 6. One of my own: a rules lab for a tile game.
//
// The person writes the rules of a tile game and plays them, beside a locked reference game that
// gets the very same moves. Every bump in their game sounds a synth voice. Arrow keys and on-screen
// buttons both move; space pauses.
//
// It assumes a package `tiles`: an event input `move`, an event output `bump`, a value output
// `score`, a knob `speed` (1 to 10), a view `board`. `voice` is the package of example 3.
//
// What this language cannot say: "show 'You win' once score passes 100", or a readout of the two
// scores' difference. A page cannot compute on outputs or react to an event output; it can only
// show them, wire them, and test the run's state and whether a text has problems.
import {
  program, wire, link, page, row, column, tabs, when,
  editor, view, knob, readout, problems, log, transport, timeline, button, text,
  send, set, restart, pauseOrResume, stepBack, resetText, setText,
  isBroken, hasProblems,
} from 'workbench'

const rules = program('rules', { package: 'tiles', file: 'rules.tiles' })
const reference = program('reference', { package: 'tiles', file: 'reference.tiles', locked: true })
const blip = program('blip', { package: 'voice', file: 'blip.voice', knobs: { depth: 0.2 } })

wire(rules.output('bump'), blip.input('note'))

const speed = link('speed', rules.knob('speed'), reference.knob('speed'))

// One move goes to both games. A helper function is fine: it runs now, while the file is read,
// and what it returns is plain actions.
const move = (direction) => [
  send(rules.input('move'), direction),
  send(reference.input('move'), direction),
]

const game = row(
  column(
    editor(rules, blip).share(3),
    when(
      hasProblems(rules, blip),
      problems(rules, blip),
      tabs({ Log: log(), Reference: editor(reference) }),
    ),
    row(
      button('Reset rules', resetText(rules)),
      button('Empty rules', setText(rules, '')),
    ),
  ),
  column(
    row(
      column(
        text('Yours'),
        view(rules.view('board')),
        readout(rules.output('score'), { label: 'score', digits: 0 }),
      ),
      column(
        text('Reference'),
        view(reference.view('board')),
        readout(reference.output('score'), { label: 'score', digits: 0 }),
      ),
    ),
    row(
      button('←', move('left')),
      button('↑', move('up')),
      button('↓', move('down')),
      button('→', move('right')),
      knob(speed),
      knob(blip.knob('cutoff'), { label: 'bump tone', size: 'small' }),
      button('Slow replay', [set(speed, 1), restart()]),
    ),
    row(transport({ step: 10 }), timeline()),
  ),
)

const broken = column(
  text('The game broke. The log says why.', { size: 'large' }),
  log(),
  row(
    button('Back 10 steps', stepBack(10)),
    button('Reset rules and start over', [resetText(rules), restart()]),
  ),
)

export default page(
  when(isBroken(), broken, game),
  {
    title: 'Rules lab',
    start: 'paused',
    shortcuts: {
      ArrowLeft: move('left'),
      ArrowUp: move('up'),
      ArrowDown: move('down'),
      ArrowRight: move('right'),
      ' ': pauseOrResume(),
      r: restart(),
    },
  },
)
