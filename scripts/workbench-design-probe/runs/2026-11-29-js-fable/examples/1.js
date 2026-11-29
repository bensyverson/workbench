// 1. The usual: one plot program, text on the left, graph on the right.
import { program, page, row, column, editor, view, knob, problems, transport } from 'workbench'

const curve = program('curve', { package: 'plot', text: 'y = sin(x)\n' })

export default page(
  row(
    column(
      editor(curve).share(3),
      problems(),
      transport(),
    ),
    column(
      view(curve.view('graph')),
      knob(curve.knob('zoom')),
    ),
  ),
  { title: 'Plot' },
)
