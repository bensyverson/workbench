# Idioms for text and growing lists in the CPU tier

Placeholders only: a word in angle brackets is a name or number you choose; everything else is literal. These are the shapes the kit accepts today, collected from [kit/docs/lambdas.md](kit/docs/lambdas.md) ("What a string can do"), [kit/API.md](kit/API.md) ("A slot's `tier`") and the kit's diagnostics. They are not a design for your task: how you split the work into helpers, what you store in a node and how you walk a tree are yours.

**Where the lambda and its helpers live.** The lambda is the arrow you pass to the slot's builder call in `workbench.js`. A helper is a top-level `function <name>(<a>, <b>) { … }` or `const <name> = (<a>) => …` in the same file, or `.fn("<name>", (<a>) => …)` on the Program. A helper's parameters have no declared types: each takes the one type every call passes.

**Text in, numbers out, text back.**

```js
const <codes> = <text>.utf16Codes();          // a read-only list of the UTF-16 code units, as numbers
<codes>.length                                // how many
const <piece> = fromUtf16Codes(<codes>, <start>, <end>);   // the string of <codes>[<start>] up to, not including, <codes>[<end>]
fromUtf16Codes(<codes>, <start>)              // to the end
<s> === <t>      <s> !== <t>      <s> + <t>   // compare and join strings: allowed in both tiers
```

`<s>.length`, `<s>.charCodeAt(<i>)`, `<s>.slice(…)` and `<s>[<i>]` are not in the language; copy the codes and read the list. A character above U+FFFF is two code units, `0xD800` to `0xDBFF` then `0xDC00` to `0xDFFF`; a code unit alone in that range is a legal value too.

**A string typed as a literal.** A local started from a string literal can be typed as that literal alone, and then refuses another string. To start a string you will later replace, make it from something typed `str`, for example `fromUtf16Codes(<codes>, 0, 0)` (an empty string), or a parameter.

**Reading an item.**

```js
for (let <i> = 0; <i> < <xs>.length; <i>++) { <xs>[<i>] }   // not empty here: no check
<xs>[<i>] ?? <default>                                       // any other read may be empty: say what then
```

A `while` test cannot contain `??`: put the read in a helper `<get>(<xs>, <i>)` that returns `<xs>[<i>] ?? <default>` and call that in the test. A `let <r> = <xs>[<i>]` that you reassign in a loop is possibly empty in the loop's test even after `<r> != null &&`; test a number a helper returns instead.

**A list that grows.**

```js
const <xs> = [];
<xs>.push(<first item>);          // the first push gives the list its item type; push a whole value
<xs>.push(<item>);                // as a statement only; its value (the length) is not available
<xs>[<i>] = <value>;              // store into an item that exists
<xs>.pop();                       // as a statement
```

A record is finished before it is pushed: `<xs>[<i>].<field> = <v>` is `L013`. A list a lambda is handed (a parameter, the text's codes) is read-only: `const <mine> = [...<xs>]` copies it. A list literal that you hand to a helper which pushes onto it or stores into it must be a list the lambda itself changes (make it with `[]` and `push`, or change it in the lambda too), else the helper gets `L020`. A list of records whose first item holds an empty list, or a list pushed onto an empty list, is `L003` (the inner list would take its type from the outer one).

**Numbers as flags and positions.** There is no integer type, only numbers. A position or a counter that several helpers share can live in a list of numbers handed to each of them: `<state>[<i>] = …` changes it for all.

**A tree as a list.** A node is a record of numbers; a child is an index into the same list; `<nodes>.length - 1` is the index of the node just pushed. Walking a tree by recursion costs call depth (the budget is 372 nested calls, and each helper in a chain counts); a loop over indices costs none.

**Budgets.** In the CPU tier the lambda runs with budgets in place of Bench's static bounds: steps (10,000,000: each loop pass and each call is one), call depth (372 nested calls) and items made (10,000,000: each list item and each code unit a string copy makes is one). A call that runs one out stops the part with `N015` and the line. `<s>.utf16Codes()` and `fromUtf16Codes(…)` cost one cell per unit. Comparing two long strings costs steps in proportion to their length.

**Calls.** A lambda calls a top-level helper, `<s>.utf16Codes()` and `fromUtf16Codes(…)`, and uses the arithmetic of lambdas.md (`**` too). It cannot call a function it was handed, or a method of a string or list other than `length` and the list operations above.
