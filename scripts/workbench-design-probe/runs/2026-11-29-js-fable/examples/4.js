// 4. A classroom page: the teacher's plot beside the student's.
import {
  program, link, page, row, column, editor, view, knob, problems, timeline, button, resetText,
} from 'workbench'

const teacher = program('teacher', { package: 'plot', text: 'y = x * x\n', locked: true })
const student = program('student', { package: 'plot', text: 'y = x\n' })

const zoom = link('zoom', teacher.knob('zoom'), student.knob('zoom'))

export default page(
  column(
    row(
      column(editor(teacher), view(teacher.view('graph'))),
      column(editor(student), view(student.view('graph'))),
    ).share(4),
    row(
      knob(zoom),
      timeline(),
      button('Reset', resetText(student)),
    ),
    problems(student),
  ),
  { title: 'Classroom' },
)
