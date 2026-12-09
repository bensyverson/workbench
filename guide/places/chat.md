# In a chat with no shell and no Workbench type

**This place is not decided yet.** This page says what it may do and what to do today.

## What it may do

Two ways are planned, and the choice between them is open:

- **A public Workbench page with its own agent.** Your reply is a link to the page, plus a request for the person to paste into its Ask box. The page's agent then builds the workbench.
- **A public page that takes files.** You write the `.bench` files in the chat; the person drops them onto the page, which checks them.

## What it waits on

The public page, and a decision on which of the two ways comes first (the "chat only" fork in the bootstrap design). Neither exists yet.

## What to do today

1. Tell the person, in one or two sentences, that building a workbench needs a shell with `wb` for now (`guide/places/shell.md`), and that a way to do it from chat is planned.
2. If they want the files anyway, write them (`guide/start.md` and the topic pages): the Program file, `packages/<package>/<package>.bench` and its `wb-package.json`. Say clearly that you could not check them, and that `wb bench check <program>.bench` is the first command to run (`wb package hash packages/<package>` clears the hash warnings it may print).
3. Do not paste or publish a built page: you cannot build one here.
