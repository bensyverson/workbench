# label

One line of words, such as a caption. `import { label } from "label"`.

A Program: `label("<name>").words("<words>").source("<web address>")`, the `.source` optional.

No ports.

| Frame | |
|---|---|
| `card` | 2 dims, with an extent: pixels from the caption's top left corner, 240 by 32 |

| View | |
|---|---|
| `caption` ("Caption") | drawn in the frame `card`: the words on a clear ground. With a `.source`, the words are a link to it (an `a` with an `href`) |

No Controls.

Its clock steps only on demand: when something arrives.
