**Difficulty: 3**

The hardest part was deciding which facts belong to the run and which to the page, and then keeping the page side from growing into a programming language. The brief's awkward cases all sit on that line: a knob that drives three knobs, a text the person cannot edit, a reset that restores a text, a page that collapses to one line when the run breaks. Each could be a property of a widget, but each is safer said once as a property of the thing it is about (`gang`, `locked`, `revert`, `when`), because then two widgets cannot disagree. Every further client I imagined wanted a condition, a formula or a handler. I stopped at `when` over the three run states and nine fixed button verbs, which covers the six clients and keeps every file fully checkable, but leaves out computed values, data-driven conditions and pages that grow. The rule I am least sure of is the implied "broken" strip: the reader shows its own unless some part names `broken`, and it is the only place where one part's attribute changes what the rest of the page does.

The language is XML with a small fixed vocabulary. Nothing was built to read it, so the six examples are checked by hand against the rules and by `xmllint` for well-formedness only. Starting texts are referenced by `src` and not handed in, since their languages are not mine to invent.

Files are in the working folder:
- DESIGN.md
- REPORT.md
- examples/1.xml
- examples/2.xml
- examples/3.xml
- examples/4.xml
- examples/5.xml
- examples/6.xml
