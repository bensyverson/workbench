//! The one prompt the in-page agent is sent: a pure function of strings. It names no package's vocabulary: angle brackets
//! stand for whatever the workbench declares, and the packages come as the data they are.

use crate::file_kind::FileKind;

/// `sample`'s cap on the text of one call.
pub const MAX_PROMPT_BYTES: usize = 256 * 1024;

/// One package as the prompt holds it: its label and the text files the agent may read (path, text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageText {
    pub label: String,
    pub files: Vec<(String, String)>,
}

/// What a prompt is made of.
pub struct PromptInput<'a> {
    /// How a workbench file is written (Bench and the workbench file's rules), as the page's docs hold it.
    pub guide: &'a str,
    pub packages: &'a [PackageText],
    /// The workbench file in force.
    pub text: &'a str,
    /// Each diagnostic in force, as the page prints it.
    pub diagnostics: &'a [String],
    /// The person's words.
    pub request: &'a str,
    /// Which kind of file is open: what the reading verbs mean for it.
    pub kind: &'a FileKind,
}

const INSTRUCTIONS: &str = r#"# Your task

A person has a workbench running on a page and asks you for a change. The workbench is one file. Below are: your tool, how such a file is written, the packages it may use, the file in force, what is listed as wrong now, and the person's request.

## Your one tool

`wb` takes `{ code }`. The code is a Bench snippet: the body of a function that returns a String. The functions below are in scope and nothing else is: they are the workbench's own commands, the same ones its command line has. The answer is the String you return. The open file's records and functions (and its constants) are in scope in your code as well (when the file builds), so call them directly with Bench values: `<function>(<record>(<field>: <value>))`. Your code cannot change the file: only `apply`, `edit` and `editAll` write. In a Bench string `{` starts an interpolation: write `\{` and `\}` for a literal brace. A finding or a trap in your code comes back with its line. A long answer is cut, so return the part you need. Each call is a function of its own: no variable lives on into the next.

A bare command line is accepted for one command: `check`, `play 4`, `edit "<find>" "<replace>"`.

```
let source = source()
if !source.contains("<something>") { return "not there" }
return check()
```

### Reading

- `source()`: the text of the file in force.
- `report()`: what the person's page has now: the file, its status and the diagnostics it lists. The list may still hold problems from earlier edits.
- `check()`: the checks of the file in force, as rows: `file:line:col CODE message`, and `tip:` rows, or that every workbench composes.
- `show()`: what the file in force is made of: its parts, their ports, wires, params and edges.
- `build()`: builds every Program of the file in force and lists the problems.
- `at(place)`: what is at a place of the file in force, `place` being `"<line>:<col>"` or a declaration's name (`"<Record>.<field>"`): its type, range and unit, its doc, where it is declared, what fits there (the members, names, labels or steps it may take) and the findings there with their fixes. Read it instead of guessing a name.
- `play(until)`: plays a fresh copy of the file in force headless and says what happened at the last instant. `until` is how long, in the workbench's time, as text (`"4"`); `""` is the default. The person's own run is not touched, and nothing the person did in it is in the copy. Nothing is pressed, dragged or typed in it.
- `run(lines)`: runs the lines of a `wb run` script on a fresh headless copy of the workbench, on a clock only a line moves, and answers what each line printed, then `<n> ok, <n> failed, <n> cascaded`. Each line is `[@<T>] <verb> <arg>=<value>`, as a String: `"names"` lists what you can address, `"press el=<element from names>"` presses a view's element as a person does, `"wait for=<seconds>"` moves the clock, `"expect text=<part> has=\"<words>\""` reads what a part says (a failed one says what it holds instead), and a line with a verb the page does not know lists the verbs. A line that fails and changes the run makes every later one cascaded: fix the first. Write the lines' quotes escaped in the Bench string: `\"`. A part on a demand clock steps only when its input arrives, so press the element that sends it. Each run starts fresh, so send every line each time.

### Changing

- `edit(find, replace)`: replaces one piece of the file. `find` must occur exactly once, spaces and line breaks included; it is replaced by `replace` as written. Prefer this.
- `editAll([[find, replace], [find, replace]])`: the same for several pieces, as one write. The pairs are applied in order, each `find` occurring exactly once in the text the pairs before it left. It is all or none: when a pair fails, the answer names it and nothing changes. Use it for changes that belong together.
- `fix()`: applies the checker's safe fixes (those that keep what the file means) to the file in force, as one write, and lists them. Suggested fixes are left for you to judge.
- `apply(text)`: `text` is the whole new file, from its first line to its last. It is refused when the file has changed since you last read it (the person may be typing): call `source()` again, or use `edit`.

Each answers a String that starts with what happened. The text is built first: a text that does not build changes nothing, and the answer lists the findings. Correct them and try again. A text that is taken is in force at once; `check()` then says whether the workbench composes. Edits that only build together must be one write: one `editAll`, or one `apply`.

## How to work

1. Look first, as far as you need to. The file and the packages are below, so you may not need to.
2. Make the change.
3. Check that it does what was asked: `check()`, `play(...)` and `run([...])` show what the parts do. Building is not the same as working.
4. Answer the person in a sentence or two: what you changed, and anything you could not do or check. Do not print the file.

The person sees each step, and can undo your whole request.

- Change what the request asks for and what that needs. Keep the rest as it is, comments included, and correct a comment your change makes false.
- You can change only this file. You cannot write or change a package.
- If the packages cannot do any of what is asked, change nothing: say what cannot be done, in a sentence or two. If they can do only some of it, apply the part that can be done and say what was left out and why.

## The file is Bench

The file is checked, then built once, so it may use constants, arithmetic, loops and the core's functions. It is not the code you give `wb`: the verbs above are not in it.

## Reading a package

Each package below comes as its sources. They say what its ports, params and views are called and what they do; the file imports a package by the package's name.

- Words in angle brackets are yours to choose; read the names and shapes from the sources.
- A part's params and wires are written as the sources and the guide show. Do not guess a name: find it in a source.
"#;

/// A block fenced with more backticks than its text holds.
fn fenced(text: &str, kind: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0).max(2);
    let fence = "`".repeat(longest + 1);
    format!("{fence}{kind}\n{}\n{fence}", text.trim_end_matches('\n'))
}

/// The bytes of a prompt.
pub fn byte_length(text: &str) -> usize {
    text.len()
}

/// The prompt for one request, from the workbench as it is now. `Err` for an empty request, or a prompt over
/// [`MAX_PROMPT_BYTES`], with its size.
pub fn build_prompt(input: &PromptInput) -> Result<String, String> {
    if input.request.trim().is_empty() {
        return Err("the request is empty".to_string());
    }
    let mut parts: Vec<String> = vec![
        INSTRUCTIONS.trim_end().to_string(),
        "# The workbench file".into(),
        input.guide.trim_end().to_string(),
        "# The packages".into(),
    ];
    for p in input.packages {
        parts.push(format!("## Package {}", p.label));
        for (path, text) in &p.files {
            parts.push(format!("Source `{}/{}`:\n\n{}", p.label, path, fenced(text, "")));
        }
    }
    parts.push("# Now".into());
    parts.push(input.kind.describe());
    parts.push("## The file in force".into());
    parts.push(fenced(input.text, ""));
    parts.push("## What is listed as wrong now".into());
    parts.push(if input.diagnostics.is_empty() {
        "Nothing.".into()
    } else {
        fenced(&input.diagnostics.join("\n"), "")
    });
    parts.push("## The person's request".into());
    parts.push(input.request.trim().to_string());
    let prompt = parts.join("\n\n") + "\n";
    let bytes = byte_length(&prompt);
    if bytes > MAX_PROMPT_BYTES {
        return Err(format!(
            "the prompt is {bytes} bytes, over the {MAX_PROMPT_BYTES} one call takes"
        ));
    }
    Ok(prompt)
}
