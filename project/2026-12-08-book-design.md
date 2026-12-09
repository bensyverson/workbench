# The book in the Rust page: design options and a recommendation

*2026-12-08, leaf `8CrETp` (book69). This is a decision doc: the shape is Ben's to pick. It brings four shapes, weighs them, recommends one, and ends with a dogfood plan for the main thread to run once Ben picks, then the questions only he can settle. Nothing here is built. The build leaf is `AdtNby`; the guide leaf that teaches it is `ypfWEI`.*

## What is already settled

- **Ben's ruling, 2026-12-08 (binding).** Not every workbench needs a full book. The authoring agent (the model following `guide/`) offers one. If the person declines, the workbench still gets a shorter, interactive Quick Start version of the book.
- **The founding proposal names four parts:** a domain language, an IDE, an agent and a book ([proposal](2026-11-23-workbench-kit-proposal.md) §10). The Rust page has the first three. §10's idea was Markdown chapters whose links reveal things in the bench by address. That idea was never built, and the JS kit's `lab:` scheme was never ported.
- **Rulings the book must keep** ([delivery decisions](2026-11-23-delivery-decisions.md), AGENTS.md):
  - Views are Bench returning typed nodes.
  - The page's chrome is Rust (A1).
  - Typed text is live: the settle is the Apply.
  - No lasting JavaScript escape hatch.
  - Serve more than the founding examples.
  - Reference work is for ideas only: copy no code or prose from Ramon's or Manuel's work.
  - Agent docs say only what a model would not guess.

## What exists to build on

- **A Markdown reader in the core.** `crates/wb-core/src/markdown.rs` (232 lines) renders the Ask transcript as wb-ui nodes. It handles paragraphs, headings (all drawn as one `h4`), lists, tables, fenced blocks, and inline code, bold and italic. It is safe by construction: model text enters only as text nodes, and it renders **no links and no images**. A book needs it extended. It does not need a second reader.
- **Things a link could point at**, all of them existing names that a checker can resolve:
  - **A Program file's `pub let`s.** The FM synth's thirteen patches are thirteen `pub let`s, switched by the function picker.
  - **A package's `examples`.** The Run pane's Presets open them; Lens Bench has five starting designs.
  - **A Program's `param(...)` lets.** A slider writes its literal back as one undo step (decision 6 of [workbench files in the page](2026-12-07-workbench-files-in-the-page.md)).
  - **Builder literals reached by a key path** (`[path.roots]`, `[path.literal]`). The FM synth's Patch panel writes its numbers this way, because it has no params.
  - **Controls** (`[control.decl]`): buttons, triggers with a hold, numbers, choices, text.
  - **Actions** (`[action.decl]`).
  - **Views and panels.** Each one is a dock pane (Ben, 2026-12-07). The generated `.controls` pane and the kit's panes (Editor, Diagnostics, Run, Debugger, Ask) are panes too.
  - **The timeline's T**, for a Program on a clock. The composed run does not join the timeline yet.
  - **Files and declarations in the Editor's picker.**
- **Texts carry a role** (`wb_core::texts::Role`: Program, Module, Example, Refusal, Data, Other). The bundle's `wb-docs` block already carries package files beside the Program, and package `README.md` files are already hashed members of a package.
- **One command vocabulary is planned.** `wb run` (leaf `QhbqGq`) runs a workbench headless, driven by commands on stdin. Its leaf asks for "one command set across headless mode, the live-page bridge and the in-page agent's snippet verbs". The bridge is leaf `JeBOAg`. A book's live links are a fourth client of that set.
- **The in-page agent** (`wb-agent`) has one tool, a Bench snippet over the `wb` verbs. Its prompt holds LANGUAGE.md and WORKBENCH.md and the open files.
- **`guide/`** teaches a model to build a workbench in about 6,350 tokens on its first read. It is written to the rule "only the non-guessable". Its trial runs Haiku, Sonnet, DeepSeek and Qwen (arm A: 8 of 9 Claude and DeepSeek legs pass).
- **Delivery** ([bootstrap design](2026-12-08-wb-bootstrap-design.md)) works in four places:
  - **shell:** `wb bundle` writes one self-contained page;
  - **artifact type:** Claude writes content files beside the type's page (`c2okgM`);
  - **CDN loader:** Claude writes a small page that holds the files inline (`7I6SDe`);
  - **chat:** the public page takes dropped files.
  A book must ride all four as plain files Claude wrote. Files Claude wrote are readable, so it may publish them.

## Ideas taken from the references (ideas only)

Each reference was read for what it does, not how. No code or prose is reused.

- **Skate** (`/Users/ben/git/workbench/local/form-skate-workbench.html`, gitignored).
  - **Four reading views:**
    - notes per preset: what to try, with links that act;
    - a shelf of short topic documents, each followed by the presets that use it;
    - a book of about 70 chapters in parts, with contents, search, previous and next, and export to one HTML page, Markdown or EPUB;
    - the API reference.
  - **About 2,400 `lab:` links act on the bench** (occurrences in the file, `grep -o` per kind). The heaviest kinds turn to a chapter, load a preset, open a file at a found text, set a param, pin a trace, play a gesture and switch a view. Others set the speed, record and replay, prefill an agent question, and toggle an overlay.
  - **Chapters pair with presets**, and end with key points and timed exercises ("two minutes", "ten minutes") made of links.
  - **A test script resolves every link** against the program: a param must exist and its value must lie in its range, and a gesture must exist. A second script renders each chapter with the app's own renderer. It checks the maths and the figures (no literal colors, no scripts), and checks that **every quoted code block occurs in the file it names**.
  - **A generated facts file** is the golden source that chapters quote numbers from.
- **The compiler workbench** ([study](2026-12-06-compiler-toolkit-study.md)): 17 chapters, each a live project open beside the text. The agent's eval scope includes the book, so the agent can read and turn it.
- **The DMG workbench** ([read](2026-11-23-dmg-workbench-read.md)): it has no book, only notes per preset and a reference view. Its `lab:` links appear only in the agent's replies (line, node, view, preset). That is the lesson: links are as useful in the agent's answers as in prose.
- **Uncommon Math** ([sketches](2026-11-23-uncommon-math-sketches.md), proposal L11–L15):
  - chapters of 94k to 220k characters, too long for any agent to read whole, so each carries a one-paragraph summary;
  - each sketch declares its own params, so a figure needs no interface code;
  - the layout puts the prose in the main column with the bench beside it.

What these say together:
- **Links that act are the heart of it.**
- **Links rot unless a program checks them.**
- **Chapters want a summary an agent can read in place of the chapter.**
- **Small, timed "try this" steps teach better than long description.**

## The questions the doc must settle

1. Where a book lives.
2. What it is written in.
3. What a live link can do.
4. How the full book and the Quick Start differ.
5. How `wb check` holds its links.
6. How it lands in an artifact.

The shapes below differ mainly on 1 and 2. Questions 3 to 6 follow from the shape picked.

## Four shapes

### Shape A: Markdown files beside the workbench, read in a Book pane

- **Files.** `book/` sits beside the entry file (the Program file or the workbench file). It holds `quick-start.md`, and for a full book, `NN-<slug>.md` chapters.
- **Links.** Ordinary Markdown links with a `wb:` destination act on the page, for example `[stop down to f/8](wb:set?param=fnumber&value=8)`.
- **Reading.** A kit-owned **Book** pane (Rust chrome, like Editor) renders the files with the extended `markdown.rs`. It has contents, previous and next.
- **Checking.** `wb check` and `wb bench check` resolve every link against the workbench, and so does the page on every settle.

For:
- Every model writes Markdown well, so the guide's added cost is the link verbs alone.
- Raw files stay readable on GitHub and in a terminal (`wb help` style).
- Prose and code are separate files, as the proposal's "four files" wanted.
- It rides every delivery place as text.

Against:
- A second checked surface (link resolution) beside the Bench checker.
- Names are strings, resolved by a new resolver rather than by the type checker.

### Shape B: The book in Bench

- **Declaration.** A `book` entry in the `ui` block, or a `book.bench` file, declares pages as Bench values, for example `page(title: "...", body: [p("..."), link(.set(fnumber, 8.0), "stop down"), ...])`.
- **Checking.** Links are typed calls, so a gone name is an ordinary A001 and a value out of range is an A009, at no new cost. The book is also hashable and replayable like any package text.

Against:
- **Bench has no multi-line string** (LANGUAGE.md has none), so prose becomes hundreds of quoted one-line fragments. That is the worst possible form for a model to write long text in, and the most tokens per word of prose.
- It is unreadable outside the page.
- It also stretches the language toward a document format it was not designed for.

### Shape C: The Quick Start as a guided tour

- **Steps.** The Quick Start is a short sequence of steps, each a sentence and one action. The page plays it as a tour: it highlights the pane the step names, waits for the person to do it (or does it on "Show me"), then offers "Next". A full book, if any, is a separate document (Shape A or D).
- **Format.** Steps are Markdown with one action per step, or a small JSON list.

For:
- It is the most "interactive" reading of Ben's word.
- It is close to the onboarding people know from apps.

Against:
- Two formats (a tour and a book), so Ben's "shorter version of the book" becomes a different thing, not a shorter one.
- A tour that waits for a gesture needs the page to observe the person's actions and match them to the step. That is new state, and it is brittle when the person wanders.
- Tours age badly when panes move: the dock is the person's to arrange.

### Shape D: The book as its own reading page, with live figures

- **Layout.** A reading-first page, the Uncommon Math layout: the book is the main column, and each figure is a live Bench view embedded in the prose, pinned to a preset and its params, for example `![the spot at f/8](wb:view?name=spots&preset=double-gauss&fnumber=8)`. The bench is reached from the page, or the page is a separate artifact that opens the workbench.
- **Strength.** It suits Lens Bench best: "optics taught chapter by chapter" with a figure in each section.

Against:
- **Each figure is a run.** Today the run worker holds one session. Several live figures are several sessions, or snapshots that are not live.
- A separate artifact cannot act on the workbench's page, because artifacts do not talk to each other.
- It is the largest build and the largest core-size cost.

### Hybrids worth naming

- **A + D later.** Links now, embedded live figures as a second stage, once the run worker can hold a second, demand-only session for a figure.
- **A with C's best idea as a link verb.** A `play` link replays a short scripted run log, so a story ("hear the envelope close") is one click, with no tour machinery.

## Weighing

| Test | A Markdown + pane | B Bench | C Tour | D Reading page |
|---|---|---|---|---|
| A model following `guide/` writes it well (Haiku included) | yes: Markdown plus a few verbs | poorly: prose in one-line strings | fair: short, but a second format | yes for prose; figures add a spec |
| A gone name is a finding | yes, by a resolver that shares the checker's names | yes, free (the type checker) | yes, same as A | yes, same as A |
| Quick Start is "a shorter version of the book" | yes: same format, one page | yes | no: a different thing | yes |
| Rides every delivery place as text Claude wrote | yes | yes | yes | separate artifact: links cannot act |
| No JS escape hatch | yes: Rust chrome, Bench views | yes | yes, but the tour overlay is new chrome | yes if figures are Bench views |
| Serves a non-founding workbench with no new kit word | yes: names come from the workbench | yes | yes | yes |
| Readable outside the page (GitHub, terminal, the agent) | yes | no | partly | yes |
| Build cost | M: reader extension, Book pane, resolver, link dispatch | M–L: language and checker work, renderer | M: A's parts plus tour state | L: several sessions or snapshots |
| Core size | small: the reader exists | small | small | larger |

## Recommendation: Shape A, with `play` links from C, and D's live figures parked

> **Ruled (Ben, 2026-12-08):** Shape A, with interactive components inline as a fast-follow; see "Ben's rulings" at the end.

The recommendation, point by point against the doc's six questions.

### 1. Where a book lives

**Files beside the entry, in `book/`, read in a kit Book pane.**

- **Layout:**

  ```
  <project>/
    <entry>.bench
    packages/…
    book/
      quick-start.md        required name; every workbench made from guide/ has one
      01-<slug>.md          a full book's chapters, in file-name order
      02-<slug>.md
      <story>.json          optional run logs that `play` links replay
  ```

- **The book belongs to the workbench (the entry), not to a package.** A book teaches a domain through one bench. A package reused in several workbenches keeps its README. Passed over: a book per package, merged when packages compose. That is right only when a package is shipped alone to many workbenches, and v1 has no such case.
- **No front matter.** The first `# ` heading is the page's title, and the first paragraph is its summary. The summary goes in the contents and in the agent's index. The presets a chapter pairs with are **derived** from its `open` links, not declared. Nothing new to learn, so nothing for the guide to teach. Parts (Skate's grouping) are parked until a book passes about 15 chapters.
- **The Book pane** is a kit pane like Editor. The editor core draws it: it owns the texts and the Markdown reader is in wb-core. It shows the contents (each page's title, folding on a narrow tile), the page, and previous and next. A layout names it with a new generated cell word, `.book`, beside `.editor` and `.controls`, both in a package's `page =` (`[ui.page]`) and a workbench file's `.show` (`[wb.page]`).
  - With no placement, a page that has a book puts the Book pane in the editor's tile.
  - **On a workbench's first visit the Book pane is in front, at the Quick Start.** After that, the person's arrangement wins (`page::dock_key`, stored per workbench). This is **For Ben 3**.
- **Book files are texts in the Editor's picker** with a new role, `Book`, under a "Book" heading. Editing one is live text, like any file: the Book pane redraws on the settle. The agent's `edit` verb can change a book file. The person's edits are saved with the other files (artifact publish, download).

### 2. What it is written in

**Markdown, the subset `markdown.rs` reads, plus links and heading levels.** The reader gains these:
- `#` to `###` as `h1` to `h3` in the Book pane (the Ask transcript keeps one small heading);
- links;
- block quotes;
- `bench` fences highlighted with the editor's own highlighter (the core already lexes Bench).

It stays safe by construction:
- a `wb:` link becomes a kit element whose click is a DOM event routed to the core, never an `href`;
- an `https:` link becomes an anchor that opens a new tab;
- **any other scheme is shown as text**;
- there is no raw HTML and no `<img>`.

No figures and no maths in the first build:
- A **static figure** would need an SVG sanitizer, and the rulings make every picture a Bench view. A figure is therefore a `show` link to a view, until live figures land (parked below).
- **Maths** is For Ben 5. Lens Bench wants equations. A small TeX-subset-to-MathML converter in Rust is the candidate (browsers draw MathML natively), but it is new surface.

### 3. What a live link can do

> **Corrected after the blind trial (2026-12-08, [findings](2026-12-08-book-trial-findings.md)):** `press=` takes the button's field name in the Control's record, checked; a link's names are the page's names (bare in a single Program, `<part>.<name>` only in a workbench file), and a `set?path` root is any top-level `let` holding a builder chain, `pub` or not; values are percent-encoded as `encodeURIComponent` does, with Bench spellings for typed values and raw text for `.text`; a multi-line value may name a fence on the same page (`with=#<id>` for ```` ```text id=<id> ````); a link click is a user gesture and starts sound; and `wb check --book-run` (below, "Later") is part of the build once `wb run` lands, because no author could see what a link did.

**A `wb:` link names one command of `wb run`'s command set (leaf `QhbqGq`), written as a URL:** `wb:<verb>?<arg>=<value>&…`.
- The verbs and argument names are that command table's, so one table serves:
  - the book;
  - headless runs (`wb run`);
  - the live-page bridge (`JeBOAg`);
  - in time, the agent's snippet verbs.
- The URL form is valid CommonMark everywhere, readable raw, and familiar to every model.
- Passed over:
  - **The command line verbatim** (`[text](<wb:set fnumber 8>)`): the same words, but a model that forgets the angle brackets writes a broken link that Markdown does not see as one.
  - **A Bench snippet per link**, as the agent's tool takes: full composition, but snippets act on the agent's headless world, not on what the reader sees, and they are heavy to write inline.

**The verbs.** A click is a person's gesture: everything it changes is undoable or ordinary navigation. A link never calls the model, and it never saves a file unless the action it names gives one.

| Link | Does | Built on (today) | `wb check` holds |
|---|---|---|---|
| `wb:open?name=<program or preset>` | opens a `pub let` of the entry file, or a package example (by file stem) | the function picker; the Run pane's Presets | the name exists, in exactly one of the two lists; did-you-mean |
| `wb:set?param=<let>&value=<literal>` | writes a param's literal, as a slider release does: one undo step | slider commit (`qlewTM`) | the param exists; the value has its type and lies in its range |
| `wb:set?path=<program>.<key path>&value=<literal>` | writes a builder literal by key path, as a Control with `to:` or a Grip writes it | `[path.literal]` write-back | the path resolves on the Program's type (`[path.roots]`); type, range and literal form (H011's rules) |
| `wb:control?name=<control>&value=<v>` (or `&press=<button>`, or `&index=<n>&hold=<seconds>`) | plays a Control as a person would: logged as an input | the Controls form; keys; `on: hold` | the Control exists; the argument fits its kind (A086's rule); in range |
| `wb:action?name=<action>` | runs an action, as its Run-pane button does | actions (`XbeuRt`) | the action exists |
| `wb:show?pane=<pane>` | brings a pane to front, reopening it if closed | the dock | a view, panel, generated pane or kit pane of this workbench |
| `wb:reveal?file=<file>&name=<declaration>` (or `&find=<text>`) | opens the file in the Editor and selects the declaration or the text | the Editor; a diagnostic's jump to its place | the file is in the picker; the declaration exists; the found text occurs exactly once |
| `wb:edit?file=<file>&find=<text>&with=<text>` | one undoable edit: "try this change to the language" | the agent's `edit` verb | the found text occurs exactly once; **the edited text checks** |
| `wb:seek?t=<seconds>`, `wb:pause`, `wb:resume` | moves the timeline | the Timeline pane (single Program; the composed run joins later) | the workbench has a clock; t ≥ 0 |
| `wb:play?log=<book/…json>` | plays a run log from its start: a scripted story | run logs (`wb bench play`, `wb play`) | the log plays clean headless |
| `wb:ask?q=<words>` | puts the words in the Ask box; **it does not send** | the Ask pane | nothing beyond non-empty |
| `wb:book?page=<file stem>&at=<heading slug>` | turns the book | new | the page and heading exist |

- **A core six for the Quick Start:** `open`, `set`, `control`, `show`, `reveal`, `book`. The guide teaches these six. The rest are for full books, listed by `wb show` (below).
- **Names in a workbench file are scoped** as the page already scopes them: `<part>.<control>`, as in `page.out["<part>.<control>"]`.
- **`set` writes the text, never a hidden value.** The Program is the text, so a link's change shows in the Editor, survives a reload and undoes like any edit. This also makes the FM synth teachable with no params: `wb:set?path=epiano.op[m].ratio&value=3.5` writes the literal the Patch panel would. (`op` is the builder's map field `[Op: OpSpec max 8]`, so `[m]` is `[path.roots]`' map form.)
- **Links in the agent's replies.** The Ask transcript uses the same reader, so a `wb:` link in an answer acts too (the DMG lesson). The agent's prompt gains the book's index: each page's title and summary, a few hundred tokens. The agent can then answer "see the chapter on vignetting" with a link. Because a click is the person's own undoable gesture, a model-written link is no more dangerous than the model's own `edit`.
- **When a link stops resolving in the page** (the person renamed a param), it draws as struck text with the reason as its tooltip. Its finding shows in Diagnostics, from the same resolver on each settle. A book finding never stops the run.

### 4. The full book and the Quick Start

**They are the same format. The Quick Start is the book's first page.** A full book is `quick-start.md` plus chapters, so writing the Quick Start first is never wasted. A person who later says "yes, the full book" grows the same folder.

**The Quick Start** (`book/quick-start.md`):
- **Purpose:** from opening the page to a changed result the person caused, in about two minutes.
- **Shape**, which the guide teaches with placeholders and `wb check` partly holds:
  1. The title, then one paragraph: what the workbench is for, in the domain's words, not the kit's.
  2. Three to seven numbered steps. Each is one or two sentences of what to do and what to see, with at least one live link. Across the steps:
     - one opens a starting point (`open`);
     - one changes a value through the UI or a link (`control`, `set`);
     - one shows that **the text is the program** (`reveal` or `edit`);
     - one says where to go next (presets, the Ask box, the book's chapters if any).
  3. Nothing about the kit itself (the dock, the timeline) beyond what the steps need.
- **Checked:**
  - a workbench with no `book/quick-start.md` is a **warning**;
  - fewer than three live links is a warning;
  - over about 400 words is a warning (a length note, not a defect: the rule of the layout findings ruling).

**The full book** (when the person accepts the offer):
- **Contents.** The chapters teach the **domain** through the bench. Lens Bench teaches optics, not Lens Bench.
- **Each chapter has:**
  - a title;
  - a one-paragraph summary (its first paragraph);
  - sections;
  - "Try it" steps made of links, small and timed (Skate's best idea, in our words);
  - key points at the end.
- **Size.** About 1,000 to 2,500 words a chapter. A full book is 5 to 15 chapters for a v1 workbench.
- **The guide's offer.** When the person says yes, the agent first writes a contents list (titles and one-line summaries) for the person to confirm, then the chapters.
- **Checked:** every link, every `bench` fence (each checks as a whole file, as `guide/`'s fences do), and **every quoted fence that names a file** (```` ```bench file=<path> ````), whose lines must occur in that file. That is Skate's quotation check, and the reason quoted code cannot drift from the package.
- **Token cost.** A model reads the index, never a whole chapter. The guide's book topic page (leaf `ypfWEI`) has the topics budget (2,500 tokens).

### 5. How `wb check` holds a book's links

- **One resolver, shared.** A small library, kept apart from markdown rendering, reads a book file into blocks and links. It resolves each link against the checked, built workbench:
  - the checker's names (Programs, params, Controls, actions, views, files, declarations);
  - the manifest's examples;
  - a key path's type;
  - the clock.

  `wb check`, `wb bench check` and the page all call it, so the check sees exactly what the page will do. It must not live in `wb-commands`, which the page core does not link.
- **Which checks.** Whichever check runs on the entry file also checks the `book/` beside it. `wb bundle` checks first and refuses on an error (its default since `e52b68e0`), so a page is never shipped with a dead link.
- **Findings** (a new code family; the build leaf picks the letters, avoiding `B`, which the checker's B003 uses):
  - **Errors:**
    - an unknown verb or argument;
    - a name that does not exist, with did-you-mean (`[decide.did-you-mean]`'s rule);
    - a value of the wrong type or out of range;
    - a seek in a workbench with no clock;
    - a found text that is missing or ambiguous;
    - an edit whose result does not check;
    - a log that does not play;
    - a `bench` fence that does not check;
    - a quoted fence whose lines are not in its file;
    - a `book` link to a missing page or heading.
  - **Warnings:**
    - no Quick Start;
    - a Quick Start with fewer than three live links, or over its length;
    - a chapter with no live link;
    - a page with no summary paragraph;
    - a non-`https` external link (shown as text).
- **A list of names for the author.** `wb show` gains the addressable names, printed as ready links: `wb:open?name=…` per Program and preset, `wb:set?param=…` with its range, `wb:control?name=…` with its kind, and so on. A small model copies a link and writes prose around it. That is "list what the model can list cheaply" (Ben's LoadHigh rule) applied to links.
- **Later, once `wb run` lands:** `wb check --book-run` runs every link in order on a fresh headless session per page and reports a link that traps or is refused at run time. It catches what name resolution cannot, such as a Control refused in the state the chapter reaches.

### 6. How it lands in an artifact

Book files are text Claude wrote, so every place carries them the way it carries `.bench` files:

| Place | How |
|---|---|
| Shell | `wb bundle` finds `book/` beside the entry (or takes `--book <folder>`) and writes each file into `wb-docs` with the role `book`; the page is one self-contained file and survives download |
| Artifact type (`c2okgM`) | the book files are content files in the manifest beside the `.bench` files; Claude reads and publishes them as its own |
| CDN loader (`7I6SDe`) | the loader Claude writes holds them inline, as it holds the `.bench` files |
| Chat / public page | dropped with the other files |

- The page's downloads (the Editor's Download) already write every text, so the book goes out with the workbench.
- An "export the book as one Markdown or HTML file" button is parked (Skate has one). Un-park when a person asks to print or share a book apart from its bench.

### What this asks of the build leaf (`AdtNby`)

1. **The reader**, extended as in question 2, still safe by construction, with tests for each scheme's treatment.
2. **The link resolver library** and its findings, called from `wb check`, `wb bench check` and the page.
3. **The `Book` role and `book/` in `wb bundle` and `wb-docs`.**
4. **The Book pane** in the editor core:
   - contents, page, previous and next;
   - the `.book` cell word in `[ui.page]` and `[wb.page]`;
   - first-visit focus.
5. **Link dispatch.** A click is routed to the instance that owns the act:
   - **the editor core** for `reveal`, `edit`, `set` (a text edit), `show` and `book`;
   - **the run worker** for `open`, `control`, `action`, `seek` and `play`, as a request the page forwards.
6. **`wb show` prints the names as links.**
7. **Two gallery workbenches carry a book or Quick Start** (the leaf's criterion), one non-founding.
8. **Docs:**
   - WORKBENCH.md and VIEWS.md get the `.book` cell;
   - a `BOOK.md` reference holds the link table and the findings, cited by rule id like the others.

The guide's topic page is `ypfWEI`'s. `wb run`'s command table (`QhbqGq`) should adopt the same verb names. If it lands first, the book takes its names; if the book lands first, `QhbqGq` takes these.

## How it serves the named workbenches

These are illustrations of what each workbench's book would hold. They are not text for the guide, which teaches with placeholders.

| Workbench | Quick Start | A full book |
|---|---|---|
| **Lens Bench** (optics, chapter by chapter) | open the double Gauss (`open?name=double-gauss`); stop down (`set?param=fnumber&value=8`) and watch the spots shrink (`show?pane=spots`); drag a radius in the section, then see the literal it wrote (`reveal?file=lens-bench.bench&name=design`); press Best focus (`control?name=bestFocus&press=…`) | a chapter each: the singlet and its focus; spherical aberration; the achromat and color; the stop and vignetting; the triplet; MTF; optimizing (`action?name=optimize`). Every chapter opens the preset it pairs with. Wants maths (For Ben 5) and, later, live figures |
| **The PEG playground** (a language) | pick the calculator (`set?path=lp.language&value=.calc` or the Control); type an expression and read the tree (`show?pane=tree`); break the grammar on purpose (`edit?file=…&find=…&with=…`) and read the error (`show?pane=errors`) | ordered choice, repetition, left recursion and why PEG refuses it, error recovery, from calc to Lisp to JSON; `edit` links make each rule change one click, and the "edited text checks" rule keeps them honest |
| **The FM synth** (sound) | open the electric piano (`open?name=epiano`); play a note (`control?name=keys&index=60&hold=1`); make it a bell (`set?path=epiano.op[m].ratio&value=3.5`); hear the phrase (`control?name=transport&press=…`) | carriers and modulators, ratios and the spectrum (`show?pane=sound`), envelopes, feedback, algorithms; `play?log=` stories for "listen to the tine die" |
| **A non-founding workbench a model makes from `guide/`** (say, arm A's epidemic model: data, sliders, plots) | the model writes it from `wb show`'s links: open the default, move the contact-rate slider (`set?param=…`), read the peak in the plot pane, change the model's text | offered, and written only on a yes |

None of these needs a kit word for its domain. Every name comes from the workbench's own text, which is the "serve more than the founding examples" test. The epidemic row is the non-founding case, and the dogfood below makes it a leg.

## Parked (to `project/backlog.md` when Ben rules)

- **Live figures in prose** (Shape D's strength): `![caption](wb:view?name=<view>&open=<program>&<param>=<v>)` draws a Bench view on its own demand-only session inside the Book pane. Un-park when the run worker can hold a second, demand-only session cheaply, or when Lens Bench's book is written and `show` links prove too weak.
- **A tour** (Shape C): un-park if the dogfood or Ben's own use shows that readers miss what a link changed (a link could flash the pane it acts on, a cheaper first step).
- **Parts, search, export, and book-wide numbering:** un-park past about 15 chapters, or on a person's request.
- **A generated Quick Start skeleton** (`wb book init` writing the steps' links for the model to fill): un-park if the dogfood shows small models failing to find names even with `wb show`'s links.
- **A facts file** (generated numbers that chapters quote and a check compares): un-park when a book quotes measured numbers that change with the package.

## Dogfood plan (for the main thread, after Ben picks a shape)

The local ruling: blind legs before the design freezes, with Sonnet and at least one Haiku, a non-game leg, a strict rule set checked by a program where possible, and output reviewed by hand ([dogfooding](dogfooding.md)). The book does not exist yet, so legs write books against a draft, and a throwaway-grade checker stands in for `wb check`'s book stage.

**What each leg gets**, set up as `scripts/guide-trial/setup.sh` does:
- the assembled `wb` tree (`SKILL.md`, `guide/`, `reference/`);
- the `wb` binary;
- one finished workbench folder;
- `BOOK-DRAFT.md`, a draft topic page the main thread writes from the ruled shape. It is at most 2,500 tokens and uses placeholders, not examples: the link table, the Quick Start shape, the chapter shape and the findings;
- `rules.md`, the rules below;
- `check-book.sh`.

There is no web access. Each leg writes `REPORT.md` with the five usual sections, per component: the link verbs, the Quick Start shape, the chapter shape, finding names, the checker. Each also records its difficulty (1 to 5) and its guesses.

**Tasks**, each a plain request with no syntax:

| Task | Workbench given | Request | Why |
|---|---|---|---|
| `synth-qs` | the FM synth (`examples/fm-synth/`) | "The person declined a full book. Write the Quick Start." | music; a workbench with no params, so `set?path=` and `control` carry it |
| `lens-book` | Lens Bench (`examples/lens-bench/`) | "The person said yes to a full book. Write the Quick Start, a contents list of the whole book, and its first two chapters." | non-game; the full-book path; optics, the case Ben named |
| `model-qs` | an arm A epidemic leg's output (`~/wb-trials/2026-12-08/epidemic-sonnet/`, copied) | "The person declined a full book. Write the Quick Start." | non-game, **non-founding**, made by a model from `guide/`: the fourth workbench the leaf names |
| `peg-qs` (if the batch has room) | the PEG playground (`examples/playground/`) | Quick Start plus one chapter | a language workbench; `edit` links |

**Models.**
- Sonnet and Haiku on every task: at least six legs.
- DeepSeek (OpenCode) and Qwen4 (pi) on `model-qs` if the batch is ganged with a guide trial, per the trial-models ruling. Ask Ben before a pi leg (it has no sandbox).
- Never Opus.
- Run Claude legs in Claude Code's OS sandbox rather than the allowlist (arm A's harness finding).

**The rules `check-book.sh` holds** (mechanical; it prints `RESULT n/m` like `check.sh`):
1. `book/quick-start.md` exists, starts with a `# ` heading, then a paragraph. It has three to seven numbered steps, every step holds a `wb:` link, and it is at most 400 words (a note, not a fail).
2. Every `wb:` link parses as `wb:<verb>?<k>=<v>…`, with a verb and argument names from the draft's table.
3. Names resolve, approximated by reading the sources:
   - `open`: a `pub let` of the entry, or a manifest example's stem;
   - `set?param`: a top-level `let <name> = param(`, and the value lies inside its `in:` range;
   - `control` and `action`: a `control <name>` or `action <name>` in a `ui` block;
   - `show`: a `fn <name>(st` in a `ui` block, or a kit pane;
   - `reveal`: the file exists, and the declaration or found text occurs once.
   - `set?path` is checked by hand. The approximation is the trial's, not the design's.
4. `edit` links: the found text occurs exactly once, and applying the edit to a copy leaves `wb bench check` (or `wb check`) at `ok`.
5. Every ```` ```bench ```` fence checks as a whole file, and every ```` ```bench file=<path> ```` fence's lines occur in that file.
6. In `lens-book`: each chapter has a title, a summary paragraph, at least three live links and a key-points list. The contents list names every chapter.

**Read by hand**, as design research (Haiku first):
- Does each link do what its sentence says?
- Does the Quick Start reach a changed result a newcomer caused within two minutes?
- Does the book teach the domain or describe the UI?
- Which verbs went unused, and which did a leg wish for? A wished verb is friction in our context, not a spec.
- How much massage did each output need to pass? The size of the massage is a finding.

Findings go in a dated findings doc, and design changes go back into this doc as marked corrections before the build leaf starts.

## Decisions made here (for Ben to check)

- **The book belongs to the workbench, not to a package.** Passed over: per-package books merged on composition. Right if packages ship alone to many workbenches.
- **No front matter; summaries and pairings are derived.** Passed over: YAML front matter (`title`, `about`, `presets`), which Bench's tools have no reader for and the guide would have to teach. Right if chapters need metadata a heading cannot carry.
- **`ask` links prefill and do not send.** Passed over: sending on click, which spends the person's model budget on a link they may have clicked to see where it goes.
- **`set` always writes the text.** Passed over: a hidden live value, as Skate's param link sets the running world until reset. Right if a book needs to change a value without touching the Program; none of the four workbenches does.
- **External `https:` links open in a new tab; other schemes are text.** Passed over: no external links at all. Skate's further-reading appendix shows their worth.
- **The resolver is shared by the page and the check**, not written twice.
- **The Book pane is drawn by the editor core.** Passed over: the run worker, which owns most targets but not the texts.

## For Ben

1. **The shape.** A (recommended), B, C, D or a hybrid. The rest of this doc assumes A.
2. **The link spelling.** URL form `wb:set?param=fnumber&value=8` (recommended), or the command line verbatim `<wb:set fnumber 8>`, which matches `wb run`'s stdin word for word but breaks silently when a model drops the brackets.
3. **What opens first.** On a workbench's first visit, is the Book pane in front at the Quick Start (recommended: the person meets the guide before the editor), or the Editor, with the book one tab behind?
4. **How hard "every workbench gets a Quick Start" is held.** A `wb check` warning when it is missing (recommended), an error (no page ships without one), or only taught by the guide.
5. **Maths and live figures in v1.** Lens Bench's book wants both. Recommended: links only in v1, with maths (TeX subset to MathML, in Rust) as the first addition if the Lens Bench book is in v1's gallery bar, and live figures parked.

## Ben's rulings (2026-12-08)

1. **The shape: A, Markdown,** on the condition that a book can include interactive components. The format must leave room for an inline component from the start (a fenced block naming a view of the workbench, drawn live in the page), even though the component itself ships later (item 5).
2. **The link spelling: the URL form** (`wb:<verb>?k=v`), as recommended.
3. **First visit: the Quick Start, in a Book tab of its own,** separate from the file browser. Opening a book `.md` from the file browser shows it in a plain Markdown text editor, as source is shown, not rendered.
4. **A missing Quick Start is a `wb check` warning.**
5. **Maths and live figures are parked as fast-follows**, not dropped. Ben: "one of the magic things in Manuel's books is having a little interactive visualization inline in the book." They are the first additions after v1's book.

Criterion CT4 is met by this section.

> **Built (leaf `AdtNby`, first half, book69):** items 1, 2, 3, 6 and 8 of "What this asks of the build leaf": `crates/wb-book` (reader, link table, resolver, the `M` codes M001 to M017), `markdown.rs` extended (`Style::BOOK`), `book/` in `wb check`, `wb bench check` and `wb bundle` (`wb-docs` entries with `"role":"book"`, `--book <folder>`), `wb show`'s `link` rows, `kit/bench/BOOK.md`, the `.book` word's rule in WORKBENCH.md and VIEWS.md, and a Quick Start for `examples/lens-bench`. Not built here: the Book pane, link dispatch, first-visit focus, `Role::Book` in the Editor's picker (item 4, 5), `wb check --book-run`. Two choices made: a missing Quick Start (M011) is `wb check`'s warning only when the host lists folders, and `wb bench check` never gives it; a part's names in a workbench file belong to the parts whose builder's `ui` block declares them.

> **Built (leaf `AdtNby`, second half, book75):** the Book pane (`crates/wb-core/src/session/book.rs`: the editor core draws it, `Style::BOOK` over the page's text, a bar to turn pages), `Role::Book` and `Open::book` (the picker lists the pages under a "Book" heading; an edit of one asks no run), link dispatch (a click is `Page::command` then `wb_book::check_command` over the page's texts, then done: `book`, `show`, `reveal`, `edit`, `set`, `open` and `ask` by the editor core; `control`, `action`, `seek`, `pause` and `resume` by the run worker through `Request::Book` and `live_book`), first-visit focus (`page::with_book_first`: Book first in the Editor's tile; `.book` placed by an author is left as written). Two choices made: `play` is not done in the page (it needs the run's first text, which the editor core does not hold; the pane says so), and a page's `at=<anchor>` turns to the page without scrolling to the heading. The Program picker (leaf `Z6tc9c`) lets `open?name=<pub let>` switch Programs in the page and on the headless page.
