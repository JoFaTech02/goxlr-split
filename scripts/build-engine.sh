#!/bin/zsh
# Compiles the Swift audio engine to where Tauri expects a bundled binary:
# src-tauri/binaries/<name>-<rust target triple>.
set -e
cd "${0:A:h}/.."
TRIPLE=$(rustc -vV | sed -n 's/^host: //p')
mkdir -p src-tauri/binaries
xcrun swiftc -O -suppress-warnings engine/main.swift -o "src-tauri/binaries/goxlr-route-$TRIPLE"
echo "engine built: src-tauri/binaries/goxlr-route-$TRIPLE"
