#!/bin/bash
# Exercise the public installer with local release archives and no network.
set -euo pipefail
HOME="$(mktemp -d)"
export HOME
trap 'rm -rf "$HOME"' EXIT
export XDG_DATA_HOME="$HOME/.local/share" XDG_CONFIG_HOME="$HOME/.config" PATH="$HOME/bin:$PATH"
mkdir -p "$HOME/bin"
cat > "$HOME/bin/curl" <<'MOCK'
#!/bin/bash
set -eu
case "${!#}" in
    https://github.com/openai/codex/releases/latest) echo "https://github.com/openai/codex/releases/tag/$TAG" ;;
    https://github.com/openai/codex/releases/download/"$TAG"/*.tar.gz)
        url="${!#}"
        cat "$HOME/${url##*/}" ;;
    *) exit 1 ;;
esac
MOCK
chmod +x "$HOME/bin/curl"

target="$(uname -m)-unknown-linux-musl"
cli="codex-$target"
host="codex-code-mode-host-$target"
for file in "$cli" "$host"; do
    echo "$file" > "$HOME/$file"
    chmod +x "$HOME/$file"
    tar -czf "$HOME/$file.tar.gz" -C "$HOME" "$file"
done
export TAG=rust-v1
link="$HOME/.local/bin/codex"
dir="$HOME/.local/opt/codex-$TAG"
bin/fili-ai install codex
[[ "$link" -ef "$dir/$cli" && -x "$dir/codex-code-mode-host" ]]
cmp "$HOME/$host" "$dir/codex-code-mode-host"

# Repair CLI-only installations without downloading the CLI again.
rm "$dir/codex-code-mode-host" "$HOME/$cli.tar.gz"
bin/fili-ai install codex
[[ -x "$dir/codex-code-mode-host" ]]
rm "$HOME/$host.tar.gz"
bin/fili-ai install codex

# A broken host download must leave the working release selected.
export TAG=rust-v2
tar -czf "$HOME/$cli.tar.gz" -C "$HOME" "$cli"
if bin/fili-ai install codex 2>/dev/null; then exit 1; fi
[[ "$link" -ef "$dir/$cli" && -x "$dir/codex-code-mode-host" ]]
tar -czf "$HOME/$host.tar.gz" -C "$HOME" "$host"
bin/fili-ai install codex
[[ "$link" -ef "$HOME/.local/opt/codex-$TAG/$cli" && -x "$HOME/.local/opt/codex-$TAG/codex-code-mode-host" ]]
