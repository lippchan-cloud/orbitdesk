#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
xcrun clang -fobjc-arc -fblocks -Wall -Werror -mmacosx-version-min=13.0 native/watch_test.m \
  -framework Foundation -framework WebKit -framework CoreBluetooth -o "$out/watch_test"
"$out/watch_test"
