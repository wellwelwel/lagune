#!/usr/bin/env bash
# Parity check of lagune-regex-scan against the TypeScript scanner it ports.
#
# The TypeScript side runs the real hook CLI with the worker pool swapped for a recorder, so each
# reading the scan asks about is saved with the core's verdict. The Rust side replays those
# verdicts as a lookup table and compares its output byte for byte and the readings it asked for.
#
# Usage: experiments/regex-rs/scan/parity/run.sh [work-dir] [--poly]
#   corpora: the regex integration tests' fixtures, edge projects, the repository itself, and
#   node_modules packages; --poly adds a polyglot project assembled from sources on this machine.
# Needs the repository's node_modules (tsx) and a Rust toolchain.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../../.." && pwd)"
work="${1:-${TMPDIR:-/tmp}/lagune-regex-scan-parity}"
poly="${2:-}"
target="${CARGO_TARGET_DIR:-$repo/experiments/regex-rs/target-scan}"

mkdir -p "$work"
work="$(cd "$work" && pwd)"
cd "$repo"

ts() { node --import tsx --import "$here/register.mjs" "$here/harness.mts" "$1"; }

echo "== corpora"
node "$here/fixtures/rewrite.mjs" "$repo" "$work"
rm -rf "$work/fixtures"
PARITY_WORK="$work" node --import tsx "$work/fixgen/main.mts"
node "$here/fixtures/jobs.mjs" "$work"
node "$here/edge.mjs" "$work"
mkdir -p "$work/repo-results"
node -e '
const [repo, work] = process.argv.slice(1);
const sets = [["-d", "."], [], ["-d", "src"], ["-d", "src/hooks/regex", "-f", "src/core/scan/walk.ts"], ["-d", "test", "-l", "3"],
  ["-d", "node_modules/@babel"], ["-d", "node_modules/playwright-core"], ["-d", "node_modules/prettier"],
  ["-d", "node_modules/typescript"], ["-d", "node_modules/vite", "-d", "node_modules/@docusaurus", "-d", "node_modules/esbuild"],
  ["-d", "node_modules/../src/../catalog"], ["-d", "/etc"], ["-d", "node_modules/.bin"], ["-d", "node_modules"]];
const jobs = sets.map((args, index) => ({ root: repo, args, out: `${work}/repo-results/${String(index).padStart(2, "0")}.json` }));
require("fs").writeFileSync(`${work}/repo-jobs.json`, JSON.stringify(jobs, null, 1));
' "$repo" "$work"
lists=(fixture-jobs edge-jobs repo-jobs)

if [ "$poly" = "--poly" ]; then
  bash "$here/poly.sh" "$work"
  lists+=(poly-jobs)
fi

echo "== build"
CARGO_TARGET_DIR="$target" cargo build -q --release --manifest-path "$repo/experiments/regex-rs/Cargo.toml" \
  -p lagune-regex-scan --example parity
parity="$target/release/examples/parity"

status=0

for list in "${lists[@]}"; do
  echo "== $list"
  ts "$work/$list.json" 2>"$work/$list.ts.log"
  "$parity" "$work/$list.json" >"$work/$list.parity.txt" || status=1
  grep -A8 '^DIFF' "$work/$list.parity.txt" || true
  tail -1 "$work/$list.parity.txt"
done

echo "== parseArgs"
node --import tsx "$here/args.mts" "$work/arg-cases.json" "$work/arg-results.json"
"$parity" --args "$work/arg-results.json" || status=1

echo "== localeCompare"
node "$here/collation.mjs" "$work/collation.json"
LAGUNE_COLLATION_CASES="$work/collation.json" CARGO_TARGET_DIR="$target" cargo test -q --release \
  --manifest-path "$repo/experiments/regex-rs/Cargo.toml" -p lagune-regex-scan collate || status=1

exit "$status"
