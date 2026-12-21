#!/bin/zsh
# Builds the Chat Mic driver into driver/build/GoXLRSplitMic.driver.
# Signs it with the first Apple Development identity in the keychain, if there is one.
set -euo pipefail
cd "${0:A:h}/../driver"

identity="$(security find-identity -v -p codesigning | awk -F'"' '/Apple Development/ { print $2; exit }')"
if [[ -z "$identity" ]]; then
    echo "No Apple Development identity found: building ad-hoc signed."
fi

cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCODESIGN_ID="$identity" > /dev/null
cmake --build build --config Release
echo "driver built: driver/build/GoXLRSplitMic.driver"
