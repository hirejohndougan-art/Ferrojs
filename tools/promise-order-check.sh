#!/usr/bin/env bash
# Checks the promise_order fuzz target's spec model against Node.js.
#
#   tools/promise-order-check.sh [programs]     (default 20000)
#
# Builds the target, runs it on random inputs with PROMISE_ORDER_DIR set so
# every program is written as <hash>.js with the model's output as
# <hash>.expected (FerroJS is checked against the model as usual), then runs
# each program on Node (unhandled rejections ignored, as in the model) and
# fails on any program whose output differs from the model's. Run it after
# changing the generator or the model. Needs `node` on the PATH.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
runs="${1:-20000}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/programs" "$work/corpus"

# A plain build is enough: the inputs are random bytes, and the generator
# reads them as choices.
(cd "$root/fuzz" && cargo build --release --locked --quiet --bin promise_order)
bin="$root/fuzz/target/release/promise_order"
# Uniformly random inputs: libFuzzer's own mutations without coverage
# feedback repeat bytes and make lopsided programs.
python3 -c '
import os, sys
d, n = sys.argv[1], int(sys.argv[2])
for i in range(n):
    with open(os.path.join(d, str(i)), "wb") as f:
        f.write(os.urandom(64 + i % 448))
' "$work/corpus" "$runs"
# -runs=0 runs each input in the corpus once.
PROMISE_ORDER_DIR="$work/programs" "$bin" -runs=0 "$work/corpus" >"$work/log" 2>&1 || {
  tail -n 40 "$work/log"
  echo "FerroJS differs from the model (above)" >&2
  exit 1
}

node - "$work/programs" <<'EOF'
const fs = require('fs');
const path = require('path');
const vm = require('vm');
const dir = process.argv[2];
process.on('unhandledRejection', () => {});
const files = fs.readdirSync(dir).filter((f) => f.endsWith('.js')).sort();
let bad = 0;
(async () => {
  for (const f of files) {
    const src = fs.readFileSync(path.join(dir, f), 'utf8');
    const want = fs.readFileSync(path.join(dir, f.replace(/\.js$/, '.expected')), 'utf8');
    const lines = [];
    const ctx = vm.createContext({ print: (v) => lines.push(String(v)) });
    vm.runInContext(src, ctx);
    // Let every job of this program run before the next starts.
    await new Promise((r) => setImmediate(r));
    const got = lines.map((l) => l + '\n').join('');
    if (got !== want) {
      bad++;
      if (bad <= 3) {
        console.log(`--- ${f}\n${src}\nmodel:\n${want}node:\n${got}`);
      }
    }
  }
  console.log(`${files.length} programs, ${bad} differ from Node`);
  process.exit(bad ? 1 : 0);
})();
EOF
