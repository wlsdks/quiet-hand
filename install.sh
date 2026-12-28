#!/bin/sh
# Installs the newest release of quiet-hand into ~/.local/bin, or into $QUIET_HAND_BIN.
# Nothing else is changed, and no administrator is asked for.
set -eu

main() {
  repo="https://github.com/wlsdks/quiet-hand"
  bin="${QUIET_HAND_BIN:-$HOME/.local/bin}"

  [ "$(uname -s)" = Darwin ] || stop "quiet-hand works on macOS only"
  # A shell under Rosetta says x86_64 on Apple silicon too.
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = 1 ] ||
    stop "there is a program for Apple silicon only; see $repo#start-in-three-steps"

  latest=$(curl -fsSLo /dev/null -w '%{url_effective}' "$repo/releases/latest")
  tag=${latest##*/}
  case $tag in v[0-9]*) ;; *) stop "no release was found at $repo/releases" ;; esac

  name="quiet-hand-$tag-macos-arm64"
  room=$(mktemp -d)
  trap 'rm -rf "${room:?}"' EXIT
  for file in "$name.tar.gz" "$name.tar.gz.sha256"; do
    curl -fsSLo "$room/$file" "$repo/releases/download/$tag/$file"
  done
  (cd "$room" && shasum -a 256 -c "$name.tar.gz.sha256" >/dev/null) ||
    stop "the file is not the one that was released; nothing was installed"
  tar -xzf "$room/$name.tar.gz" -C "$room"

  mkdir -p "$bin"
  # Moved into place whole: a running server keeps the program it was started with.
  cp "$room/$name/quiet-hand" "$bin/.quiet-hand.new"
  mv -f "$bin/.quiet-hand.new" "$bin/quiet-hand"
  echo "$("$bin/quiet-hand" --version) is in $bin"
  case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "$bin is not in your PATH, so give your AI app the full path: $bin/quiet-hand" ;;
  esac
}

stop() {
  echo "$1" >&2
  exit 1
}

# Called at the end, so that a download that breaks off runs nothing.
main
