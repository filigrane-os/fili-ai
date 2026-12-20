# fili-ai

<p align="center"><img src="docs/screenshot.png" alt="Lia, the assistant drawer, after renaming a folder of photos" width="820"></p>

Lia, the optional AI assistant of [Filigrane](https://github.com/filigrane-os/filigrane). Filigrane works without it: the
assistant is one client of the file and command contracts of `docs/api.md` of the distribution.

## Features

**The drawer** (Mod+Y)
- A drawer on the right edge, docked or floating, three widths and resizable by hand.
- A rail of sessions, each with the icon of the application it is about; sessions and their history are kept.
- New session, new session for the focused application, rename, All Sessions, archive, unlink from its application, stop.
- Answers rendered as Markdown, in bubbles or as one text (Ctrl+1 / Ctrl+2); text is selectable, Ctrl+drag selects a block,
  several entries can be picked (Shift for a range) and copied.
- Enter adds a line, Shift+Enter or Ctrl+Enter sends.
- Files attached by dropping or pasting them.
- Forms when the agent asks a question (`ask_user`, Claude Code only).
- Permission requests with Allow and Deny, also announced by a notification; a notification when a turn is finished.

**Ask from anywhere**
- Mod+Y notes the focused application and its selection; the note shows as a chip that you can remove.
- Mod+Ctrl+Y or "Ask Lia…": a small floating field. Enter sends and opens the drawer, Shift+Enter sends without opening it.
- Each application brings a hidden brief (`shell/lia/<app_id>.md`): its `ctl` commands and what not to do. Lia drives the
  applications by these named commands, not by screenshots or simulated keystrokes, which takes far fewer tokens.
- Your own additions go in `~/.config/filigrane/lia/<app_id>.md`.

**Agents and the bar**
- Claude Code, Codex or opencode, side by side: `fili-ai claude`, `fili-ai codex`... start one (downloaded the first time),
  `fili-ai open` chooses it in the launcher, `fili-ai prompt [--agent AGENT] TEXT` asks without a terminal. `fili-ai use`
  only picks the default agent; each agent keeps its own options (`FILI_AI_ARGS_CLAUDE`, `FILI_AI_ARGS_CODEX`,
  `FILI_AI_ARGS_OPENCODE`). Also `install`, `update`, `status`. `FILI_AGENT_MODEL` picks a model.
- The `agent` module of the fili-bar: one entry per running agent, named after its work; a click brings its Aéroport tab or
  herdr pane to the front; plan usage in the tooltip; choice of the agent.
- Incident handler: a crash or an error of an application can be handed to Lia.

| Program | Role |
|---|---|
| `fili-ai` | the one command (launcher): `toggle`, `show`, `hide`, `here [TEXT]`, `ask TEXT`, `act NAME`, `sessions`, `send`, `use`, `install`, `update`, `status` |
| `fili-ai-window` | the window: a drawer on the right edge (Qt Quick on the layer-shell, through `layer-shell-qt`), the small floating field, the About card and the Debug panel. One instance at a time, driven by commands; it ends when it is closed and no agent works for it |
| `fili-ai-daemon` | keeps the sessions and their history, talks to the agent (Claude Code, Codex, opencode), serves the permission requests |
| `fili-ai-session` | the terminal sessions of the agents (hooks and status line, state for the bar) |

What the package brings to the desktop (`make install-data`): the launcher and its catalog, the `.desktop`, the bar module `agent`
(`shell/fili-bar/agent/`), the fallback menu, the `ctl` catalog (`fili-ai ctl`, `fili-api show fili-ai`), the incident handler
("Ask Lia"), the prompts and the briefs (`data/prompts/`, `shell/lia/<app_id>.md`).

Build: `make`, test: `make check` (unit tests and the API validator). Settings: `~/.config/filigrane/fili-ai.toml`
(`fili-ai.toml` of this repository documents them); the theme follows `theme.toml` and `fili-theme`.

Needs Qt 6 (declarative, wayland), `layer-shell-qt`, `wl-clipboard`, `libnotify`.

## Weight

Measured on each release, the drawer open and idle (resident memory, CPU averaged over 10 s).

| Version | Window RAM (RSS) | Window CPU | Daemon RAM (RSS) | Daemon CPU |
|---|---|---|---|---|
| 0.7.0 | 159 MB | 0.2 % | 2 MB | 0 % |
