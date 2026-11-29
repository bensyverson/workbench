// 2. The usual, altered: problems and log share one place; a readout of area beside the graph.
import {
  program, page, row, column, tabs, editor, view, knob, readout, problems, log, transport,
} from 'workbench'

const curve = program('curve', { package: 'plot', text: 'y = sin(x)\n' })

export default page(
  row(
    column(
      editor(curve).share(3),
      tabs({ Problems: problems(), Log: log() }),
      transport(),
    ),
    column(
      row(
        view(curve.view('graph')),
        readout(curve.output('area')),
      ),
      knob(curve.knob('zoom')),
    ),
  ),
  { title: 'Plot' },
)
