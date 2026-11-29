#!/usr/bin/env bash
# Tech-debt reference guard (CI): every `unimplemented!("tech_debt #n")`
# in the code must point at an existing numbered entry in docs/tech_debt.md.
set -euo pipefail

fail=0
err() { echo "TECH-DEBT ERROR: $*" >&2; fail=1; }

[ -f docs/tech_debt.md ] || err "docs/tech_debt.md is missing"

# ids referenced in code
used=$(grep -rhoE 'unimplemented!\("tech_debt #[0-9]+"\)' crates/ 2>/dev/null \
  | grep -oE '[0-9]+' | sort -u || true)
if [ -z "$used" ]; then
  echo "tech-debt check: OK (no unimplemented! markers found)"
  exit 0
fi

# ids documented in the ledger (rows start with "| N |")
documented=$(grep -oE '^\| [0-9]+ \|' docs/tech_debt.md | grep -oE '[0-9]+' | sort -u || true)

for id in $used; do
  echo "$documented" | grep -qx "$id" || err "code references tech_debt #$id but the ledger has no entry #id"
done

# also check doc references to #n only for crates/ sources (docs may
# legitimately reference future items)
echo "referenced ids: $(echo $used | tr '\n' ' ')"
if [ "$fail" -ne 0 ]; then
  echo "tech-debt reference check FAILED" >&2
  exit 1
fi
echo "tech-debt check: OK"
