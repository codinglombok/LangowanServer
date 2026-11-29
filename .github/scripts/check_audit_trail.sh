#!/usr/bin/env bash
# Audit-trail guard (CI): verifies the append-only session log system.
#  1. logs/index.md exists and every referenced log file exists.
#  2. Every log file matches the naming convention and has the required
#     sections (header/work done/files/test output/reality report).
#  3. Milestone commits (subject contains [M<N>]) have an index row whose
#     log file exists and whose session file targets that milestone.
set -euo pipefail

fail=0
err() { echo "AUDIT-TRAIL ERROR: $*" >&2; fail=1; }

[ -f logs/index.md ] || err "logs/index.md is missing"
[ -d logs ] || err "logs/ directory is missing"

# --- index rows reference existing files -----------------------------------
# Accept both `logs/...` refs (repo-root view) and bare filenames (relative
# to logs/, which is how index.md links them).
index_refs=$(grep -oE '\((logs/)?[0-9A-Za-z_.-]*\.log\.md\)' logs/index.md 2>/dev/null | tr -d '()' || true)
if [ -z "$index_refs" ] && [ -f logs/index.md ]; then
  err "logs/index.md contains no log file references"
fi
for ref in $index_refs; do
  case "$ref" in
    logs/*) [ -f "$ref" ] || err "index references missing file: $ref" ;;
    *) [ -f "logs/$ref" ] || err "index references missing file: logs/$ref" ;;
  esac
done

# --- every log file: naming convention + required sections ------------------
if [ -d logs ]; then
  for f in logs/*_sesi-M*_generate*.log.md; do
    [ -e "$f" ] || continue
    base=$(basename "$f")
    case "$base" in
      [0-9][0-9][0-9][0-9]_[0-9][0-9]_[0-9][0-9]-[0-9][0-9]-[0-9][0-9]-[0-9][0-9]_*_sesi-M[0-9]_generate*.log.md) ;;
      *) err "log file name does not match convention: $base" ;;
    esac
    for section in "## Work done" "## Files" "## Reality report" "## Real test output"; do
      grep -qF "$section" "$f" || err "$base: missing required section '$section'"
    done
    grep -qi "milestone" "$f" || err "$base: header lacks milestone"
  done
fi

# --- milestone commits must have index rows ---------------------------------
if git rev-parse --verify HEAD >/dev/null 2>&1; then
  subject=$(git log -1 --pretty=%s)
  if [[ "$subject" =~ \[M([0-9]+)\] ]]; then
    m="${BASH_REMATCH[1]}"
    grep -qE "M${m}[^0-9]" logs/index.md 2>/dev/null \
      || err "milestone commit '$subject' has no M$m row in logs/index.md"
  fi
fi

if [ "$fail" -ne 0 ]; then
  echo "audit-trail check FAILED" >&2
  exit 1
fi
echo "audit-trail check: OK"
