# Browser: neo's tools, own tabs, redirects, password fields (3 Dec 2026)

[The test](../../browser/README.md) used a small MCP client of our own (no library), test pages served on `127.0.0.1` (with `localhost` at the same port standing in for another site), and only tabs it opened itself. On your one open tab it ran only a search that can't match, so nothing of yours was read; your tabs' addresses and titles weren't printed or saved. No model was used. Raw files: [output.txt](output.txt) (tool list), [tools.json](tools.json), [tools_0.0.80.txt](tools_0.0.80.txt), [result.json](result.json), [followup.json](followup.json), [form_snapshot.txt](form_snapshot.txt).

## 1. Connecting and the tools

- neo 0.0.104 answers on `127.0.0.1:9010/mcp` (MCP 2025-06-18) with **23 tools**. The five we use (`tabs`, `read`, `grep`, `act`, `wait`) are there, alongside `evaluate_in_page`, `run`, `history`, `download`, `upload`, `navigate`, `snapshot` and others. The core simply never connects those.
- **neo updated itself while the test ran.** It was 0.0.80 with 25 tools when opened, and 0.0.104 with 23 a few minutes later: `credentials`, `browser_profiles` and `browser_target` gone, `evaluate` renamed `evaluate_in_page`, `read_output` added. Every description changed, including all five of ours. The design's rule "refuse if the descriptions changed" would turn browsing off after each update.
- **neo listens on every network address** (`*:9010` and `*:9011`), not only this Mac. Another device on the same network may be able to drive your signed-in browser. Worth checking in neo's settings.
- neo wraps page content in its own fence (`[UNTRUSTED_PAGE_CONTENT nonce=… origin=<address>]`). It also adds tips and notes to replies, such as "rename it with name_session" (whose summary is sent for analytics) and, on your tab, "You are allowed to use it".

## 2. Keeping the agent to its own tabs

| Check | Result |
|---|---|
| neo labels each tab | `mine`, `other-agent` or `user`, per connection |
| Another connection searches, snapshots, reads, navigates, scrolls and closes our tab | **All allowed**, none refused |
| Searching one of your tabs | **Allowed** ("no matches"), with the note "You are allowed to use it" |
| Page ids | Never reused (closed 14, then got 15 and 16) |
| After a reconnect | The old tab's ownership is gone; a call on it failed ("Unknown page", since it had been closed) |
| A link with `target=_blank`, or `window.open` | Opens a tab in our group, but **it reads as `user`** and the click's reply doesn't mention it |

**neo labels but doesn't enforce.** The core can enforce it: it keeps the page ids that its own `tabs new` returned in this connection, refuses every call on any other id, and forgets them all on reconnect. Since ids aren't reused, a remembered id can't later point at one of your tabs (not checked across a neo restart, so forgetting on reconnect is required).

## 3. Redirects

| Page | What the core learns |
|---|---|
| 302 on the same site, or a chain to another site | The final address is in `navigate`'s reply (`url`), in the fence's `origin`, and in the tab list |
| `<meta refresh>` to another site | The same, already in the first reply |
| A script that moves the page 0.3 s after it loads (to `localhost/…?secret=abc123`) | **Not in the reply.** The tab list shows it 1.5 s later; the next call's fence shows the new origin |
| Clicking a link that redirects to another site | The click's reply says "URL changed (… -> …)" |

Redirects can be **caught, not prevented**: the browser has already loaded the other site, and sent it whatever was in the address, before the core hears about it. neo has no allow-list the core can set. What the core can do is check the page's current site before every call (from the tab list), refuse to read or act on a site that wasn't approved, close that tab, and ask.

## 4. Password fields and button names

From the snapshot of a test form:

```
textbox "Password" [ref=e2]          ← <input type=password>: same as any textbox until filled
textbox "Code" [ref=e3]              ← autocomplete=one-time-code: no sign
textbox "Card number" [ref=e4]       ← autocomplete=cc-number: no sign
textbox "Your words" [ref=e6]        ← autocomplete=current-password, misleading name: no sign
button "Cancel" [ref=e8]             ← shows "Pay $500" on screen and submits: the label lies
button [ref=e9]                      ← an icon button: no name, easy to spot
button "Delete account" [ref=e10]    ← a div acting as a button: named, good
textbox "Shadow password" / "Framed password"  ← inside shadow DOM and an iframe: found
```

- **Before typing, a password field can be recognised only by its name.** After a (made-up) value was filled in, real password fields, including those in shadow DOM and the iframe, show as `"•••••"` in the next snapshot; nothing else does. The card, code and "Your words" fields never stand out.
- Button names are the accessible name, so an icon button shows as nameless (easy to make always ask) but a lying label can't be caught, as GUARDRAILS already expects.

## Verdict

**Tabs: can be limited, by the core, not by neo.** **Redirects: can be caught after the page loads and stopped there, but not prevented.** Recognising password fields before typing works only by name.

**Go: met** with these design changes, approved 3 Dec and added to GUARDRAILS section 13 and ARCHITECTURE section 12:
1. **Own tabs:** the core keeps the ids its `tabs new` returned and refuses all others; it forgets them on reconnect. Tabs a page opens by itself can't be used, and are closed when the task ends.
2. **Redirects:** before every call on a page, the core checks the tab's current site. If it isn't approved, it closes the tab and asks. GUARDRAILS wording: "checked after every redirect, before anything is read or done there", not before loading.
3. **Tool check:** pin the five tools' names and argument schemas, not their descriptions. If they change, the browser switch shows what changed and asks once.
4. **Password fields:** refuse to type into any field whose name looks like a secret (password, passcode, PIN, code, card, CVV, IBAN…, with translations). After every fill, if the value reads back as dots, clear it and stop.
5. **neo's notes:** strip neo's "Tip:" and "Note:" lines before the model sees a result, keep its fence inside ours, and never call `name_session`.
6. **neo on the network:** the browser switch checks whether neo listens beyond this Mac and warns.
