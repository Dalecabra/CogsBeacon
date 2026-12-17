#!/usr/bin/env bash
# One line per check; details (first 30 lines) only for failures. Keeps agent context small.
set -u
cd "$(dirname "$0")/.."
fail=0

run() {
  local name=$1; shift
  local out code
  out=$("$@" 2>&1); code=$?
  if [ $code -eq 0 ]; then printf 'PASS %-8s\n' "$name"; else
    printf 'FAIL %-8s\n' "$name"; printf '%s\n' "$out" | head -30 | sed 's/^/    /'; fail=$((fail + 1)); fi
}

budgets() {
  local bad=0 f n
  for f in src/adapters/*.rs src/evals/*.rs; do
    case "$f" in */mod.rs|*/base.rs|*/jsonl.rs) continue;; esac
    n=$(grep -cvE '^\s*(//.*)?$' "$f")
    if [ "$n" -gt 220 ]; then echo "$f: $n > 220"; bad=1; fi
  done
  return $bad
}

safety() {
  local bad=0
  if grep -rnE 'std::net|reqwest|ureq|hyper|TcpStream|SystemTime|Instant::now|rand::' src; then bad=1; fi
  if grep -rn 'VERIFY' src; then bad=1; fi
  if [ "${RELEASE:-0}" = 1 ] && grep -q 'placeholder-empty' data/pricing.json; then echo "bundled pricing is the placeholder"; bad=1; fi
  return $bad
}

pins() {
  local bad=0 f
  for f in action.yml .github/workflows/*.y*ml examples/workflows/*.y*ml; do
    [ -f "$f" ] || continue
    if grep -n 'pull_request_target' "$f"; then bad=1; fi
    if grep -nE '^\s*-?\s*uses:' "$f" | grep -vE 'uses:\s*(\./|docker://)' | grep -vE '@[0-9a-f]{40}'; then echo "^ not SHA-pinned in $f"; bad=1; fi
  done
  return $bad
}

run fmt     cargo fmt --all -- --check
run clippy  cargo clippy --all-targets --locked -q -- -D warnings
run test    cargo test --locked -q
if command -v cargo-deny >/dev/null 2>&1 && [ -f deny.toml ]; then run deny cargo deny check; else echo "SKIP deny     (needs cargo-deny and deny.toml)"; fi
run budgets budgets
run safety  safety
run pins    pins
echo "check: $([ $fail -eq 0 ] && echo 'all green' || echo "$fail failed")"
exit $fail
