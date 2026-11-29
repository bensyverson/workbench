// 3. A synth: three voices, a step sequencer and a mixer.
import { program, wire, link, page, row, column, editor, view, knob, transport } from 'workbench'

const lead = program('lead', { package: 'voice', file: 'lead.voice' })
const pad = program('pad', { package: 'voice', file: 'pad.voice' })
const bass = program('bass', { package: 'voice', file: 'bass.voice' })
const keys = program('keys', { package: 'keys', file: 'song.keys' })
const mixer = program('mixer', { package: 'mixer', file: 'main.mixer' })

wire(keys.output('played'), lead.input('note'))
wire(lead.output('signal'), mixer.input('a'))
wire(pad.output('signal'), mixer.input('b'))
wire(bass.output('signal'), mixer.input('c'))

const depth = link('depth', lead.knob('depth'), pad.knob('depth'), bass.knob('depth'))

export default page(
  column(
    row(
      column(
        editor(lead, pad, bass, keys, mixer),
        row(transport(), knob(depth)),
      ),
      column(
        row(view(lead.view('face')), knob(lead.knob('cutoff'))),
        row(view(pad.view('face')), knob(pad.knob('cutoff'))),
        row(view(bass.view('face')), knob(bass.knob('cutoff'))),
        view(mixer.view('meter')),
      ),
    ).share(3),
    view(keys.view('grid')),
  ),
  { title: 'Synth' },
)
