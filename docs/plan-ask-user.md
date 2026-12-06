# Plan: `ask_user`, structured questions from Lia

Status: plan, nothing implemented (2026-12-06).

## Why

Answers are rendered as markdown (display only). Checkboxes in markdown cannot work as input: Lia never learns what was
ticked and cannot wait for it. Interaction needs a real request that blocks the agent until the user answers, like the
permission requests already do.

## What exists

- `fili-ai-daemon mcp ID` (crates/fili-ai-daemon/src/main.rs, `mcp()`): an MCP server started by the agent, one tool,
  `approve`, used as `--permission-prompt-tool`. `ask_user()` sends `{"op":"ask"}` to the daemon and the connection waits for
  `{"ev":"answer"}`.
- The daemon keeps the pending request in `Session.asks`, broadcasts `{"ev":"ask",...,"status":"pending"}`, and
  `resolve_ask()` writes the answer back and stores the result in the history.
- The window shows it in `Bubble.qml` (`kind: "ask"`, Allow/Deny buttons, `Chat.answer(rid, bool)`).

Limit: the MCP server is injected for the `claude` agent only (`--mcp-config`). Codex and opencode need their own MCP
config entry for the same server; until then `ask_user` is a Claude feature and the prompt must not promise it elsewhere.

## Design

1. **Tool** `ask_user` next to `approve` in `tools/list`:
   `{ "title": str, "fields": [ { "id", "type": "choice"|"multi"|"text"|"confirm", "label", "options": [..], "default" } ] }`.
   The result returned to the agent is JSON: `{ "answered": true, "values": { "<id>": ... } }` or `{ "answered": false }`
   when dismissed or cancelled.
2. **Daemon**: a new request kind reuses the `ask` plumbing (same pending list, same `waiting` state, same notification
   when the drawer is out of sight). `{"op":"form",...}` / `{"ev":"form",...,"status":"pending"|"answered"|"cancelled"}`;
   the answer carries `values`. The settled form is stored in the history with its values.
3. **Window**: a `FormBubble.qml` built from `Fili.UI` controls (checkboxes, radio buttons, text field, Send and Skip
   buttons). Once answered it is read-only and shows the chosen values. No new kit component is expected; if one is
   missing it goes to fili-ui first.
4. **Brief** (`data/prompts/lia/_default.md`): when to use it (a choice among a few options, a confirmation with several
   parts, missing parameters) and when not to (a single yes/no a sentence can ask, long forms).
5. **Contract**: document the events in the header of `main.rs` and in `docs/api.md` of the distribution; the `ctl`
   catalogue gets an `answer-form` action only if the window needs to be scripted (tests do).

## Tests

- Daemon: unit test of the request/answer round trip with `values`, cancel and session archive while pending.
- Window: `TestMain.qml` cases for a form event, the answer, and the read-only state in the history.
- Live: ask Lia to plan something with options; tick, send, check she uses the values.

## Out of scope

Markdown task lists stay display only. Persisting ticks of arbitrary markdown is not planned.
