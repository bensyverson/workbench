# The plain page's fetch: a slice of stage 8a, settled (2026-12-22)

Leaf `dy7Hf0`. It gives a page that is no Claude artifact what [`wb run --live`](2026-12-22-live-fetch-slice-design.md) has: a Program's `Fetch`, performed. Decided by the main thread, session 120, against the code at `4a4583ad`; the last section says when Ben would pick otherwise. Readers it must serve: a dashboard over an open API (no key, only reads, shown to people who did not write it), a converter with a key in a header, a form that posts an entry to a person's own service on `localhost`, and a workbench of several parts, one of which fetches.

## What a browser does, as seen

Brave 159, headless, a page and a server on two loopback ports, 2026-12-22 (a throwaway script; each row becomes a test). Safari was not probed.

| Asked | Seen |
|---|---|
| `redirect: "manual"` and a 302 | an `opaqueredirect`: status 0, no headers, no `location` |
| a POST with no header of its own, to a server that does not allow the page | **the server got it**, body and all; the page got `TypeError: Failed to fetch` |
| a POST with a header of its own, to the same | only the `OPTIONS` before it arrived; the page got the same `TypeError` |
| a body in gzip | already decoded; `content-encoding` is not among the headers |
| `Date`, `DNT`, `Via`, `Set-Cookie`, `Accept-Charset`, `Access-Control-Request-Method`, `User-Agent`, `X-HTTP-Method: TRACE` set by the page | dropped without a word; `new Request(…).headers` no longer has them |
| a header value past Latin-1 | `new Request` throws |
| the response's headers | the few CORS lets through, unless the server names more |

## Who may be called

**A page calls the origins of the Program as it was opened, and asks for no further grant.** That list exists ([host.destination]): it is locked at the open, and an edit that names another origin is held on the card. A page is something a person opened, and any page may read an open API; a card that every reader of a dashboard must press teaches them to press it. `wb run` names each origin because it runs unseen, with a person's keys at hand. In the page, a key is the grant: it is typed for one origin, by name.

A write is held for the person as [host.approval] says; that dialog exists. `?deny=host.net.call` takes it all away. An artifact stays as it is: not offered.

**A workbench's parts fetch too**, as they ask and call tools: `SessionRun::fetch` leaves them out today. Its run is not recovered ([host.outcome]).

## The key

**The value is held by one JavaScript module, `web/secrets.js`, and by nothing else.** It is in no wasm instance, no worker, no message between them, no call the page traces, and no storage. The core knows a name, an origin, and whether the page holds a value for them.

- **When it is asked for:** the first time a request to an endpoint with an `auth` is about to go, before the store, the limit and the approval, where a tool call's listing is asked (`session_run/tools.rs` is the pattern: one question out for a key, those that need it waiting in push order). The run worker asks `{file, origin, secret}`; the page answers *held* or *no*. A key is asked for by its request, never by opening the page.
- **The dialog** is the page's own, drawn by `web/secrets.js` over everything: the file, the secret's name, the origin, one masked field, *Use this key* and *Not now* (Escape). It says that the key goes to that origin alone and is forgotten when the page closes. The name and the origin are set as text.
  - The focus goes to the dialog, not the field: what a person was typing elsewhere must not land in it. Return in the field is *Use this key*, and neither button takes a press in the first half second.
  - `type="password"`, `autocomplete="new-password"`: a password manager must not fill in another site's key.
  - A value is 8 to 8,192 visible ASCII characters, spaces around it cut, by one rule with `wb`'s: the numbers come from Rust through `abi.js`.
- **No key press in the dialog reaches the core or the run.** `web/dom.js` listens for keys on the document, while the event is still on its way down, so stopping it at the dialog is too late: the listeners themselves must leave alone what the dialog holds, key-ups and pointer events too.
- **It is held under (file, origin, secret's name)**, so another file opened in the same page is asked again: with the first one's key it could read an account and send what it read to an origin of its own. A person opening a file of a name already held forgets that name's keys.
- ***Not now*** makes that request, and later ones that need that key, `.refused(why: .declined)`, until the person starts a run: held in the run worker beside `Tools`, cleared where `Tools` is. After the first it is the run's own answer, so a Program that asks again on it comes to rest ([host.outcome]).
- **A 401 to a request that carried the key drops it**, if it is still the one held, and the outcome is `.done` as any status. The next request asks again, and the dialog says that the server refused the last one. Otherwise a mistyped key could be mended only by a reload.
- **Nothing is kept.** No storage, no list of keys.

No agent verb, book link, view or message opens, fills or presses the dialog.

## The request

**The core writes the call; the page sends it and judges nothing about what it means.** `Request::Perform` carries for a fetch, as for a tool, a call in JSON: `method`, `url`, `headers`, the body in base64, `most` (one blob), `ms` (120,000), and for an `auth` the `header`, what goes before the value (`"Bearer "` or nothing), the origin and the secret's name. `wb-host` makes it from the same `url_of` and header code as `--live`, and reads the reply. It sets no `user-agent` and no `accept-encoding`.

The page, in a module of its own:

1. Makes a `Request` with `mode: "cors"`, `credentials: "omit"`, `redirect: "manual"`, `cache: "no-store"`, `referrerPolicy: "no-referrer"`, no `integrity` and no `keepalive`, its body as bytes.
2. **Checks it against the call before it sends**: the URL reads the same, and each header is there with its value (spaces around it cut, equal names joined as the browser joins them). Whatever the browser would drop or change stops the request, unsent. `User-Agent` alone is let go: the browser's own is sent, and HOST.md says so.
3. Sends it once. Nothing is retried.
4. Reads the body as it comes, up to `most`, then cancels it. One time limit covers all of it.
5. Searches the headers and the body for the value of every key the page holds, before anything leaves the module. A body reaches the page decoded, so the rule against an encoded one is not needed here.
6. Answers with a fact, not a sentence: the response, or `unsent` with the header or `url`, `unread` (the `TypeError`), `redirect`, `time`, `tooLarge`, `echo`, `noKey`, `broken` (the body stopped). The words are `wb-host`'s.

> **Corrected in the build (2026-12-22).** The call's `auth` names the file too, as a key is held for one. *Not now* is
> forgotten wherever `Tools` is, so an edit that restarts the run and a lost worker ask again too. The browser's top
> layer is in the order dialogs are shown, so the page puts the key's dialog back on top when another opens, and takes no
> click for half a second after it closes: the second of a double click would press *Send* beneath it.
>
> **Corrected again (2026-12-26).** An outcome that says nothing was sent was still counted as handed over; it is now
> taken off the tally ([host.outcome]), by a note beside the outcome, which is logged as before. After the dual review:
> a header value is visible ASCII, spaces and tabs; the key's dialog keeps the focus from a write's dialog that opens
> beneath and gives it back once it goes; Escape waits the same half second as the buttons; a press that begins just
> after it has gone is held back as a click is; and a restart of the editor core forgets every key.

## Outcomes

| What happened | Outcome |
|---|---|
| a response, whatever its status, but a redirect | `.done` |
| the browser would not send it as asked | `.failed`, naming the header or the URL; nothing was sent |
| no readable reply: no such host, no connection, a refused certificate, a server that does not let a page call it | `.failed`: the server could not be reached, or does not let a page call it; for a write, `; it may have been done` |
| a redirect | `.failed`: a browser does not say where it leads; for a write, `; it was sent` |
| a time limit, a body that stopped | `.failed`; for a write, `; it may have been done` |
| a body past the limit | a read: `.refused(why: .tooLarge)`; a write: `.failed`, may have been done |
| the value of a key in the response | as in [host.live] |
| *Not now*, or a key gone between the question and the sending | `.refused(why: .declined)`; nothing was sent |
| an answer the core cannot read | `.failed`; for a write, may have been done |

## What must never happen

- A key's value anywhere but in `web/secrets.js` and the one header it is for: not in a record, a log tail, a store, storage, a bundle or a file the page gives, the DOM once the dialog has closed, a wasm memory, a message to a worker, the page's trace, the console or an error.
- A key sent to an origin it was not typed for, for another file, or over a redirect.
- A key press in the dialog reaching the run, the core or a Program's key.
- A write performed with no yes, or before its kept values are stored.
- What leaves differs from what was judged, but for the browser's own headers.
- A cookie, a stored login or a referrer sent.
- A write told `.refused`, or told nothing was sent, that may have been done.
- A request sent twice; one with no outcome, or two; one performed by a replay, or for a worker that is gone.
- An artifact that offers it, or tries.
- A dialog that cannot be left, or that comes back after *Not now*.

## Tests

`wb-host`: the call and the reply, each row above. `wb-core`: the flow in `SessionRun`, with a page that answers *held*, *no*, late, twice or never. `web/test`: both modules with a fake `fetch` and the fake DOM; the relay. **In a real browser** (`scripts/host-conformance/chromium.js` drives one): a bundled page and two loopback servers, for every row of the first table, one read, one write with its yes, a key typed. **The canary** is there: a random key, typed; then the record, the log, the page's storage, a page saved from the page, the document, the console and everything posted to a worker are searched for it, by a search first shown to find a value planted on purpose. It is slow, so it is a prerelease check.

## Passed over, and when to pick it

| Decision | Instead, if |
|---|---|
| No grant for the origins a page was opened with | people open files by strangers in their own page: a card that lists the origins once for a file |
| A key is typed at each visit | a dashboard with a key is opened daily: *Keep it in this browser*, with a warning, since any page of the same site (every project of one `github.io` account) can read it |
| The page searches for the key, not the core | the search grows past the value as it is: then the core must hold the value |
| A redirect is `.failed` | a service that answers with one is wanted: following it needs an endpoint for where it leads, and a browser will not say |
| No most for a visit, as `--live-most` | a Program is seen to call without end: the author's `limit` is the tool for now |
| `User-Agent` is let go, any other dropped header fails | Programs that run in both places trip over a second one |
| No model on a plain page | next: it needs this key, a row that says where the model is, and a provider that lets a page call it |
