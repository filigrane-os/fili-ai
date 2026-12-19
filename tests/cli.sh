#!/usr/bin/env bash
# Checks the bin/fili-ai launcher without any agent: a fake HOME, an ai.env, fake agents that write their arguments.
#
#   tests/cli.sh          (from the repository; exit code 1 on any failure)
set -u
repo="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
ok() { echo "ok - $1"; }
ko() { echo "FAIL - $1"; fails=$((fails + 1)); }
check() { if [ "$2" = "$3" ]; then ok "$1"; else ko "$1 (got [$2], want [$3])"; fi; }

export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/home/.config" XDG_STATE_HOME="$tmp/home/.local/state" LANG=C LC_ALL=C
unset XDG_DATA_HOME
mkdir -p "$HOME/.config/filigrane" "$tmp/bin"
for a in claude codex opencode; do
    printf '#!/bin/sh\nfor x in "$@"; do printf "%%s|" "$x"; done >"%s/%s.args"\n' "$tmp" "$a" >"$tmp/bin/$a"
done
# A download would go through curl: it must not happen when only the default agent changes
printf '#!/bin/sh\necho "$@" >>"%s/curl.calls"\nexit 1\n' "$tmp" >"$tmp/bin/curl"
chmod +x "$tmp/bin/"*
export PATH="$tmp/bin:$PATH"
conf="$HOME/.config/filigrane/ai.env"
fili() { "$repo/bin/fili-ai" "$@" </dev/null >"$tmp/out" 2>&1; }
args() { cat "$tmp/$1.args" 2>/dev/null; }

# Older ai.env: one FILI_AI_ARGS, for Claude Code (the reported bug: Codex exits on --dangerously-skip-permissions)
printf '%s\n' "FILI_AI=claude" "FILI_AI_ARGS='--dangerously-skip-permissions --add-dir /x'" "FILIGRANE_DIR=/repo" >"$conf"
fili codex
check "fili-ai codex never gets the options of Claude Code" \
    "$(args codex)" "--no-daemon|-c|check_for_update_on_startup=false|-C|$HOME/work|--add-dir|/repo|--sandbox|workspace-write|--ask-for-approval|on-request|"
fili claude "hello"
check "fili-ai claude keeps its options and the prompt" "$(args claude)" "--add-dir|/repo|--dangerously-skip-permissions|--add-dir|/x|hello|"
fili -- codex
check "fili-ai -- codex: a prompt to the default agent" "$(args claude)" "--add-dir|/repo|--dangerously-skip-permissions|--add-dir|/x|codex|"

# use: the default only, no download, the options stay with their agent
fili use codex
check "use codex downloads nothing" "$(cat "$tmp/curl.calls" 2>/dev/null)" ""
check "use codex sets the default" "$(grep -cE "^FILI_AI='?codex'?$" "$conf")" 1
check "use codex keeps the options of Claude Code in its own variable" \
    "$(grep '^FILI_AI_ARGS_CLAUDE=' "$conf")" "FILI_AI_ARGS_CLAUDE='--dangerously-skip-permissions --add-dir /x'"
check "use codex empties FILI_AI_ARGS (no options of its own)" "$(grep '^FILI_AI_ARGS=' "$conf")" "FILI_AI_ARGS=''"
check "use keeps the other lines" "$(grep -c '^FILIGRANE_DIR=/repo$' "$conf")" 1
fili
check "the default agent is now codex, without Claude's options" "$(args codex | grep -c dangerously)" 0
fili claude
check "claude still has its options beside codex" "$(args claude)" "--add-dir|/repo|--dangerously-skip-permissions|--add-dir|/x|"
echo "FILI_AI_ARGS_CODEX='-s read-only -a never'" >>"$conf"
fili use claude
check "back to claude: FILI_AI_ARGS = its own options" "$(grep '^FILI_AI_ARGS=' "$conf")" "FILI_AI_ARGS='--dangerously-skip-permissions --add-dir /x'"
fili codex
check "codex gets its own options" "$(args codex | sed 's/.*\/repo|//')" "-s|read-only|-a|never|"
fili use ollama
check "ollama shares the options of codex" "$(grep '^FILI_AI_ARGS=' "$conf")" "FILI_AI_ARGS='-s read-only -a never'"
fili use claude
fili use nonsense
check "use refuses an unknown agent" "$(grep -cE "^FILI_AI='?claude'?$" "$conf")" 1
echo "FILI_AI_ARGS_OPENCODE='--model \"x/it'\\''s\"'" >>"$conf"
fili use opencode
check "quotes survive a change of default" "$(grep '^FILI_AI_ARGS=' "$conf")" "FILI_AI_ARGS='--model \"x/it'\\''s\"'"
fili use claude

# prompt: unattended
fili prompt --agent codex "fix it"
check "prompt --agent codex: exec, no approval option (exec has none)" \
    "$(args codex)" "--no-daemon|-c|check_for_update_on_startup=false|exec|--skip-git-repo-check|-C|$HOME/work|--add-dir|/repo|-s|read-only|fix it|"
fili prompt "two words"
check "prompt: the default agent, claude -p" "$(args claude)" "-p|--add-dir|/repo|--dangerously-skip-permissions|--add-dir|/x|two words|"
fili prompt --agent opencode "q"
check "prompt --agent opencode: opencode run" "$(args opencode)" "run|--model|x/it's|q|"
fili prompt --agent nope "q" && ko "prompt refuses an unknown agent" || ok "prompt refuses an unknown agent"
fili prompt && ko "prompt without text fails" || ok "prompt without text fails"

# status: the default and the options of each agent
fili status
check "status names the default agent" "$(grep -c '^Default agent: claude' "$tmp/out")" 1
check "status shows the options of codex" "$(grep -c '^Options of codex: -s read-only -a never' "$tmp/out")" 1

# open / key: an agent in a terminal of its own, the default unchanged
printf '#!/bin/sh\nfor x in "$@"; do printf "%%s|" "$x"; done >"%s/term.args"\n' "$tmp" >"$tmp/bin/fili-terminal"
mkdir -p "$HOME/.local/bin"
printf '#!/bin/sh\necho "{}"\n' >"$HOME/.local/bin/fili-context"
printf '#!/bin/sh\ncat >"%s/launcher.in"\necho codex\n' "$tmp" >"$HOME/.local/bin/fili-shell"
chmod +x "$tmp/bin/fili-terminal" "$HOME/.local/bin/"*
fili open codex
check "open codex starts codex in a terminal" "$(cat "$tmp/term.args")" "-e|bash|-lc|exec ~/.local/bin/fili-ai \"\$@\"|fili-ai|codex|"
check "open notes the context" "$(cat "$XDG_STATE_HOME/filigrane/context.json")" "{}"
fili open
check "open without agent: the chosen one" "$(cat "$tmp/term.args")" "-e|bash|-lc|exec ~/.local/bin/fili-ai \"\$@\"|fili-ai|codex|"
check "open lists the default first" "$(head -1 "$tmp/launcher.in" | cut -f1)" "claude"
check "open does not list none" "$(grep -c '^none' "$tmp/launcher.in")" 0
check "open keeps the default" "$(grep -cE "^FILI_AI='?claude'?$" "$conf")" 1
fili key
check "key: the default agent" "$(cat "$tmp/term.args")" "-e|bash|-lc|exec ~/.local/bin/fili-ai \"\$@\"|fili-ai|"

echo "$fails failure(s)"
[ "$fails" -eq 0 ]
