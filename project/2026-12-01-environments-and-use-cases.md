# Five places a workbench should work

*2026-12-01, session 30. Ben's list, written down so later designs are checked against it. Not all are for the first slice. The notes under each are the integrator's, not rulings. Earlier rulings that bear on 1 to 3 are in [delivery decisions](2026-11-23-delivery-decisions.md).*

**Ben, 2026-12-01:** `bensyverson/wb` will be the bootstrap repo, separate from this one, so it stays tight and focused. The five are captured, not to be worked out yet.

## 1. Hosted web app (Ben)

The workbench runs at a public address. People add Packages by hand and make their own apps, or enter an API key and use the agent to compose a new DSL, its glue and UI.

- **There today:** the page loads uploaded packages; the in-page agent composes a workbench file only.
- **Missing:** an API-key path ([backlog](backlog.md), ruled order: `sample`, Anthropic key, OpenAI-compatible); an agent that writes packages, not only the workbench file.
- **Risk:** someone else's package is code with the page's privileges, beside a stored key. Needs an isolation design (separate origin or sandboxed frame) before a public host.

## 2. A Claude.ai conversation (Ben)

The person names a repo (the bootstrap repo, `bensyverson/wb`) and a task. Claude reads its instructions, takes the HTML template as the base of an Artifact, builds the DSL and runs it there.

- **There today:** the kit runs as an artifact's sibling files (probe); `kit/START.md` and `kit/API.md` teach building a language.
- **Ruled:** a repo link is the entry; the wrapper is fetched, never read, and published unchanged beside the data files.
- **Missing:** the wrapper, the playbook, a release to fetch; today's folder is over 300 files, two publish calls.
- **Risk, untried:** Claude Code's publishing instructions say to read a file Claude did not write before publishing it. That conflicts with "never read". Probe in a real Claude.ai chat, along with whether its sandbox can fetch the repo.

## 3. A Claude Code conversation (Ben)

Pointed at the repo, an agent with a terminal (Claude Code, OpenCode, Pi) installs `wb` and iterates on checker and interpreter results.

- **There today:** `wb` checks, shows, runs headless and previews panels; blind agents already work this way.
- **Missing:** a way to install it (the package is private, Node 26 or later); a playbook; input, replay and test verbs (`Wluweo`).

## 4. Part of a build process (Ben)

`wb` as a build tool producing, say, an ESP32 binary, a shader or a macOS app.

- **There today:** the typed IR; emitters for JS and GLSL.
- **Missing:** a native backend ([backend direction](2026-11-24-backend-direction.md)), a build verb with reproducible output, and a way for a package to say what its target provides.

## 5. Embedded in another app (Ben)

The core runs headless inside an existing web or native app.

- **There today:** `kit/core` uses no DOM and no Node built-ins.
- **Missing:** a declared public API and versioning. A host that forbids runtime code evaluation, or a native app with no JS engine, needs ahead-of-time output, which is case 4.

## Across all five

- **Distribution:** one versioned release that a page, a terminal and a host app all take.
- **Trust:** whose code runs, and with what.
- **Public surface:** which modules are promised.
- **Design check:** a new contract should name which of these it serves and which it would shut out.
