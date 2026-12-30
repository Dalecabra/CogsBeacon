#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Regenerate every committed file that is derived from the code: the basic golden, the demo
# reports, the README comparison, the sample comment and the site demo. Afterwards `git status` shows what changed.
set -euo pipefail
cd "$(dirname "$0")/.."

make golden
cargo build --release --locked
bin=target/release/cogsbeacon
demo=examples/demo

report() {  # a gate may fail by design: 0 and 1 are both fine
  local code=0
  "$bin" report "$@" || code=$?
  [ "$code" -le 1 ] || { echo "regen: report exited $code" >&2; exit 1; }
}

report --usage "$demo/usage-base.jsonl" --evals "$demo/evals-base.jsonl" \
  --config "$demo/cogsbeacon.toml" --out "$demo/base"
report --usage "$demo/usage-head.jsonl" --evals "$demo/evals-head.jsonl" \
  --config "$demo/cogsbeacon.toml" --baseline "$demo/base/report.json" --out "$demo/head"
cp "$demo/head/report.md" docs/sample-comment.md
cp "$demo/head/report.html" site/demo.html
"$bin" verify "$demo/head/report.json" --usage "$demo/usage-head.jsonl" --evals "$demo/evals-head.jsonl" \
  --config "$demo/cogsbeacon.toml" --baseline "$demo/base/report.json"
COGSBEACON_UPDATE_README=1 cargo test --locked --test derived_sync -q readme_numbers_match_demo -- --exact
