// 5. A player: the synth of 3 with nothing to read. Grid, meter, one large level knob.
import { program, wire, page, row, column, when, view, knob, text, isBroken } from 'workbench'

const lead = program('lead', { package: 'voice', file: 'lead.voice' })
const pad = program('pad', { package: 'voice', file: 'pad.voice' })
const bass = program('bass', { package: 'voice', file: 'bass.voice' })
const keys = program('keys', { package: 'keys', file: 'song.keys' })
const mixer = program('mixer', { package: 'mixer', file: 'main.mixer' })

wire(keys.output('played'), lead.input('note'))
wire(lead.output('signal'), mixer.input('a'))
wire(pad.output('signal'), mixer.input('b'))
wire(bass.output('signal'), mixer.input('c'))

export default page(
  when(
    isBroken(),
    text('Something went wrong'),
    column(
      row(
        view(keys.view('grid')).share(3),
        view(mixer.view('meter')),
      ),
      knob(mixer.knob('level'), { size: 'large' }),
    ),
  ),
  { title: 'Player', start: 'running' },
)
