#!/usr/bin/env bash
# Wall-clock comparison of the FerroJS interpreter with QuickJS (task 1.15,
# D-115). Not a gate step: wall time depends on the machine.
#
#   tools/vs-quickjs.sh [--runs N] [--only a,b] [--out FILE]
#
# Uses `qjs` from $QJS or the PATH. Ubuntu ships an old release
# (`apt-get install quickjs`, 2021-03-27); the current one builds in about
# a minute from https://github.com/bellard/quickjs (`make qjs`). Record
# which one you used: they differ by up to 1.8x on some scripts.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
qjs="${QJS:-$(command -v qjs || true)}"
if [ -z "$qjs" ] || [ ! -x "$qjs" ]; then
  echo "need QuickJS: set QJS=/path/to/qjs, or apt-get install quickjs,"
  echo "or build it: git clone https://github.com/bellard/quickjs && make -C quickjs qjs"
  exit 2
fi
cd "$root"
cargo build --release --locked -q -p ferrojs-cli -p ferrojs-bench --bin ferrojs --bin vsqjs
echo "FerroJS $(git rev-parse --short HEAD) vs $("$qjs" -h 2>&1 | head -1) ($qjs)"
exec "$root/target/release/vsqjs" --ferrojs "$root/target/release/ferrojs" \
  --reference "$qjs" --name QuickJS "$@"
