#!/bin/sh
# Builds the three sample apps and the watcher the tests need, side by side.
set -e
cd "$(dirname "$0")"
mkdir -p build
swiftc -O swiftui/main.swift -o build/swiftui &
(cargo build --quiet --manifest-path tauri/Cargo.toml --target-dir build/cargo && cp build/cargo/debug/quiet-hand-tauri-sample build/tauri) &
swiftc -O watch.swift -o build/watch &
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
) &
wait
