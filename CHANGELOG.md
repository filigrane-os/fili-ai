# Changelog

## 0.8.0

- Codex: the code mode host that matches its version is installed alongside it.
- Themes may bring ornaments ([decor] of the theme file, see the noel theme).
- Menus: one taller than the window scrolls, a submenu without room beside its menu takes its place with a row to go back,
  and the arrow keys skip separators and unavailable entries in submenus too (fili-ui kit v0.46.0).

## 0.7.0

- Several agents side by side: `fili-ai AGENT [prompt]` starts any agent (downloaded the first time), whatever the default;
  `fili-ai open [AGENT]` chooses it in the launcher and opens it in its own terminal; FILI_AI is only the default agent.
- `fili-ai use` only sets the default and downloads nothing; the options stay with their agent (FILI_AI_ARGS_CLAUDE,
  FILI_AI_ARGS_CODEX, FILI_AI_ARGS_OPENCODE): Codex no longer gets Claude Code's options and exits on them.
- `fili-ai prompt [--agent AGENT] TEXT`: unattended (claude -p, codex exec, opencode run).
- The drawer passes Claude Code only its own options (FILI_AI_ARGS_CLAUDE), never those of another default agent.
- Bar: "Open an agent…" in the right-click menu; "Choose the default agent…".
- tests/cli.sh checks the launcher with fake agents (make test).

## 0.6.3

- Bar: the plan limits stay visible on a crowded bar (the module no longer compacts to its icon).

## 0.6.2

- Bar: DONE fades after 2 minutes (the one of the chat too) and a stale ASK after 10 minutes, instead of staying until looked at.
- Bar: the two plan limits (5h, 7d) stay next to the icon while ASK or DONE is shown, instead of being hidden by it.

## 0.6.1

- The "Claude Code needs you" notification closes once the request is settled (allowed, refused, answered in the terminal, or the turn ended); it names the project, so that the right bubble is closed when several sessions wait.

## 0.6.0

- The bar shows the 5-hour and weekly plan limits next to the icon, as two small lines, instead of the number of sessions (yellow from 90 %). Needs the matching fili-shell; an older one shows the icon alone.

## 0.5.2

- The bar module calls fili-ai by name: "Choose the agent…" and the right-click menu did nothing on an installed system, where fili-ai is a package in /usr/bin

## 0.5.1

- Agent panel of the bar: one entry per running agent (`/clear` and `/resume` no longer leave ghosts), named by the title of its session.
- A click on a session brings up its Aéroport tab or herdr pane (Aéroport 3.14.0), not only a window.
- Plan usage in the tooltip no longer disappears or goes back: what each session reports is merged, a stale or partial report replaces nothing.

## 0.5.0

- The answers of Lia are shown as markdown (lists, bold, code, tables, links) in the bubbles and while they are written.
- New `ask_user` tool: Lia can ask structured questions (one choice, several choices, yes/no, short text). The drawer shows a
  form, the answers go back to the agent, and the settled form stays in the history. Claude only for now; the brief tells
  Lia when to use it. Plan: `docs/plan-ask-user.md`.

## 0.4.3

- New icon: a portrait of Lia in a framed tile.

## 0.4.2

- Theme: fili-ui 0.20.0 (the theme's colours by name, secondary and info roles).

## 0.4.1

- The window follows the theme in use, named themes included (Luxe...): the theme is read by the kit.

## 0.4.0

- The "Text" view: a switch bubbles / text in the header (also Ctrl+1, Ctrl+2 and View > As Bubbles / As Text in the bar).
  The session becomes one text where a selection runs over as many entries as one wants; Ctrl + drag takes a block (a table
  of the answer).
- Picking entries: a check in the margin of a bubble under the pointer, a click on an entry then picks it, Shift+click picks a
  range; a bar says "N selected" with Copy and Cancel (Esc cancels, Ctrl+C copies).
- fili-ui kit v0.13.0.

## 0.3.0

- fili-ui kit v0.9.1 (night ink look): the current session on the neutral selection wash, the kit's hover, text selection in the kit's colour.

## 0.2.2

- The `fili-ui` kit is v0.7.1: a clearer selection (a translucent wash of the accent instead of grey steps) and a × at the top right
  of the kit's dialogs, as in the other applications.

## 0.2.1

- In the drawer, Enter adds a line and Shift+Enter (or Ctrl+Enter) sends, as in every message composer of Filigrane. The small floating field (one line) still sends on Enter.

## 0.2.0

- The interface controls (theme, buttons, scroll, debug panel, About card) come from the shared `fili-ui` kit instead of local copies.
- The text of the conversation is selectable and copyable (select with the mouse, Ctrl+C), and can be pasted into the input.
- The session rail no longer has a gap between the header and its first icon.

## 0.1.4

- The bottom left corner of the session rail follows the rounded corner of the drawer.

## 0.1.3

- The drawer is stuck to the right edge of the screen, and the gap between it and the windows is the one between two windows
  (`gaps` of niri): the margin of the layer surface is added to its exclusive zone by the compositor, which made the gap twice as large.

## 0.1.2

- The xbps package replaces the former packages `fili-ai-daemon` and `fili-ai-session` (their programs are part of `fili-ai`
  now), so that an update does not stop on a file conflict.

## 0.1.1

- The icon: a line portrait of a girl with long wavy hair, on the nuit tile of the brand.
- Fix: the `agent` bar module did not load from the package (`AgentState is not a type`): its state is now loaded by URL.
- The permission notification closes once the request is settled, wherever it was answered.
- Generic names, without compatibility with the previous ones (beta): `FILI_AGENT_MODEL` (model of the requests scoped to an
  application) and `FILI_AGENT_IA` (marker of the drawer sessions for the hooks of the agents).
- Tests of the conversation logic (`fili-ai-window --test`, 58 checks, run by `make check` and the CI).
- The About card shows the icon.

## 0.1.0

First release of Lia (fili-ai) as an application of its own, out of the Filigrane distribution.

- The window (`fili-ai-window`): a drawer on the right edge (Qt Quick on the layer-shell, docked or floating, resizable), the
  session rail with application icons, the small floating field of "Ask Lia…", notifications for permissions and finished
  turns, the application noted by Mod+Y as a chip, files attached by drop or paste, rename, All sessions, the About card, the
  Debug panel and its incidents, the theme of Filigrane (light mode, accent) and a French catalog.
- One instance driven by commands: `fili-ai toggle|show|hide|here|ask|act NAME`, `fili-ai ctl`.
- The daemon (`fili-ai-daemon`) and the terminal sessions (`fili-ai-session`), moved with their history.
- The package brings its bar module, its fallback menu, its `ctl` catalog, the incident handler, the prompts and the briefs
  (`lia/`, the older `rob/` is still read).
