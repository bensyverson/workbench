# The other way to declare: a `host` block (a draft, not the design)

**This is not the design, and `check.sh` does not check it.** The design is [HOST.md](HOST.md): a Program declares nothing, and the kit finds each capability from what the Program uses. This page is the alternative that was weighed against it: a `host` block beside the `ui` block that lists every capability a Program uses, with its options. It is here so you can say, from having written a Program, which of the two you would rather write and read, and why. Everything else in HOST.md holds unchanged: the types in `host.bench`, `persist` aside (below), the `.file` Control, the rules on effects, outcomes and the log.

Syntax shown as `<name>` is a placeholder.

## The block

```
pub host <B> {
  /// <what a person is told this is for, as a permission prompt shows it>
  <instance>: .<capability>(<port label>: <port>, <option>: <value>, …)
}
```

- **At most one per package**, beside its `language <B>` and `ui <B>` blocks, `pub` as they are. `<B>` is the language's root builder.
- **Each entry binds `step` ports to one capability.** The ports stay ordinary ports of `step` (an event input, an event output, a value input), so nothing finds a port by its type: the block says which port the host feeds. A port of a `host` type that no entry binds is refused, and so is an entry whose port's type is not the capability's.
- **The instance name is the capability's address**: in the run's log, in `wb show`, in a permission prompt and in a refusal ("`<instance>` needs `host.image`, which this place does not offer").
- **The block is the Program's whole manifest**, with what other declarations already say: a `.file` Control in `ui` (unchanged: picking a file is still a Control and a gesture) needs no entry.

## The entries

| Entry | Binds | Options |
|---|---|---|
| `.wallTime(into: <port>, resolution: <r>)` | a value input `<port>: WallTime` of `step` | `resolution: .second \| .minute \| .day` (default `.second`): how often the logged value changes |
| `.store(fields: [<field>, …])` | fields of the state record, kept between visits | none. In this draft there is no `persist` word: the entry names the fields instead |
| `.save(requests: <out>, outcomes: <in>)` | an event output `<out>: inout [Save max <n>]` and an input `<in>: [Saved max <m>]` | `maxBytes: <n>` (a larger save is `.refused(.tooLarge)`) |
| `.decode(requests: <out>, outcomes: <in>)` | `inout [Decode max <n>]` and `[Decoded max <m>]` | `formats: [.png, .jpeg, …]` (a place that reads none of them refuses the run up front) |
| `.encode(requests: <out>, outcomes: <in>)` | `inout [Encode max <n>]` and `[Encoded max <m>]` | none |
| `.text()` | nothing: allows the calls `lower` and `upper` anywhere in the package | none |

## A Program in this form

```
use host { WallTime, Save, Saved, … }

record <State> { <field>: <T>, <kept>: <T>, … }

pub language <B> {
  fn init(p: <B>) -> <State> { … }
  fn step(st: inout <State>, p: <B>, <clock>: WallTime, <asks>: inout [Save max <n>], <answers>: [Saved max <m>]) { … }
}

pub host <B> {
  /// <why the Program reads the date>
  <instance>: .wallTime(into: <clock>, resolution: .day)
  /// <why it keeps values>
  <instance2>: .store(fields: [<kept>])
  /// <why it saves files>
  <instance3>: .save(requests: <asks>, outcomes: <answers>)
}

pub ui <B> { … }
```

## The two side by side

| Capability | By use (the design) | In a `host` block |
|---|---|---|
| a file a person gives | a `.file` Control | the same; no entry |
| the wall clock | `step` takes `<w>: WallTime`, found by its type | `step` takes a value input; an entry binds it, with a resolution |
| values kept between visits | `persist` on a state field | an entry names the fields |
| save, decode, encode | an output of the request type and an input of its outcome, found by their types | the same ports; an entry binds each pair, with options |
| text calls | calling `lower` or `upper` | allowed only with a `.text()` entry |
| what the Program uses | `wb check` prints it | the block is it, and `wb check` prints it too |

## What to say about it

If you were asked to compare: which form told you more while writing, which would tell a reader more, where the block's options would have changed your Program, and whether you would have left every option at its default.
