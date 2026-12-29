#!/bin/sh
# Builds the six sample apps, a bystander and the two watchers the tests need, side by side.
set -e
cd "$(dirname "$0")"
mkdir -p build
jobs=""
swiftc -O swiftui/main.swift -o build/swiftui & jobs="$jobs $!"
(cargo build --quiet --manifest-path tauri/Cargo.toml --target-dir build/cargo && cp build/cargo/debug/quiet-hand-tauri-sample build/tauri) & jobs="$jobs $!"
swiftc -O late.swift -o build/late & jobs="$jobs $!"
swiftc -O papers.swift -o build/papers & jobs="$jobs $!"
swiftc -O wide.swift -o build/wide & jobs="$jobs $!"
swiftc -O bystander.swift -o build/bystander & jobs="$jobs $!"
swiftc -O watch.swift -o build/watch & jobs="$jobs $!"
swiftc -O marks.swift -o build/marks & jobs="$jobs $!"
(
  cd electron
  [ -d node_modules/electron ] || npm install --ignore-scripts --no-audit --no-fund --silent
  version=$(node -p 'require("./node_modules/electron/package.json").version')
  if [ ! -d "node_modules/electron/dist/Electron.app/Contents/Frameworks/Electron Framework.framework" ]; then
    # Electron's own unpacking leaves a broken app behind under recent Node.
    zip=$(node -e 'require("@electron/get").downloadArtifact({version:process.argv[1],artifactName:"electron",checksums:require("./node_modules/electron/checksums.json")}).then(p=>console.log(p))' "$version")
    rm -rf node_modules/electron/dist
    ditto -xk "$zip" node_modules/electron/dist
  fi
) & jobs="$jobs $!"
# One failed build fails the whole; a bare `wait` would hide it.
for job in $jobs; do wait "$job"; done
