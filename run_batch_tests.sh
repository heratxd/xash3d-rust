#!/usr/bin/env bash
# Pass 2 (central): run cargo test in every batches/*/ crate, report pass/fail per batch.
# Usage: ./run_batch_tests.sh [report.md]   (default: BATCH_TEST_REPORT.md)
set -u
cd "$(dirname "$0")"
REPORT="${1:-BATCH_TEST_REPORT.md}"
{
  echo "# Batch test report"
  echo "date: $(date -Is)"
  echo
  echo "| batch | result | passed | failed |"
  echo "|---|---|---:|---:|"
} > "$REPORT"
pass=0; fail=0; notest=0
for d in batches/*/; do
  [ -f "$d/Cargo.toml" ] || continue
  name=$(basename "$d")
  out=$(cd "$d" && timeout 120 cargo test 2>&1)
  rc=$?
  p=$(printf '%s' "$out" | grep -oE '[0-9]+ passed' | awk '{s+=$1} END {print s+0}')
  f=$(printf '%s' "$out" | grep -oE '[0-9]+ failed' | awk '{s+=$1} END {print s+0}')
  if [ $rc -eq 0 ]; then res=PASS; pass=$((pass+1));
  elif printf '%s' "$out" | grep -q '^error'; then res=FAIL; fail=$((fail+1));
  else res=FAIL; fail=$((fail+1)); fi
  echo "| $name | $res | $p | $f |" >> "$REPORT"
  if [ "$res" = FAIL ]; then
    { echo; echo "## $name log (tail)"; echo '```'; printf '%s\n' "$out" | tail -40; echo '```'; } >> "$REPORT"
  fi
done
{ echo; echo "TOTAL: pass=$pass fail=$fail"; } >> "$REPORT"
echo "pass=$pass fail=$fail -> $REPORT"
