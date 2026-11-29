#!/usr/bin/env bash
# i18n guard (CI): zero hardcoded UI strings + locale key parity.
#  1. No visible element in the desktop UI carries literal text; visible
#     strings come from data-i18n / data-i18n-title keys.
#  2. Every data-i18n / data-i18n-title key used by the UI exists in en.ftl.
#  3. All locale files carry exactly the same key set as en.ftl.
#  4. FTL files stay single-line (no continuations) — mirrors the unit test.
set -euo pipefail

UI=crates/app/ui
EN=locales/en.ftl
fail=0
err() { echo "I18N ERROR: $*" >&2; fail=1; }

for f in "$UI"/index.html "$EN" locales/id.ftl; do
  [ -f "$f" ] || err "missing file: $f"
done

# --- 1. no raw text in visible elements --------------------------------------
# Elements whose entire content is a literal string (not an attribute, not a
# comment). data-i18n elements are empty in the HTML by design.
raw=$(grep -vE '^\s*(<!--.*-->|$)' "$UI/index.html" \
  | grep -oP '<(h1|h2|h3|p|button|label|span|option|a|title|footer|li|td|th|div)\b[^>]*>[^<]+' \
  | grep -vP '^\s*<' || true)
if [ -n "$raw" ]; then
  err "raw text found in UI markup (must use data-i18n):"
  echo "$raw" >&2
fi

# --- 2. referenced keys exist in en.ftl --------------------------------------
keys=$(grep -ohE '(data-i18n|data-i18n-title)="[^"]+"' "$UI/index.html" \
  | sed -E 's/.*="([^"]+)"/\1/')
for key in $keys; do
  grep -qE "^${key} = " "$EN" || err "key '$key' used in index.html but missing in en.ftl"
done
# keys referenced from JS via tr('...') or tr("...")
jskeys=$(grep -ohE 'tr\(\s*[`"'"'"'][a-z0-9-]+[`"'"'"']\s*\)|tr\(`[a-z0-9-]+-\$\{[^}]+\}`\)' "$UI/main.js" || true)
for key in $jskeys; do
  case "$key" in
    *'${'*) continue ;;  # dynamic template keys are built from checked prefixes
  esac
  k=$(echo "$key" | sed -E 's/tr\(\s*[`"'"'"']([a-z0-9-]+)[`"'"'"']\s*\)/\1/')
  grep -qE "^${k} = " "$EN" || err "key '$k' used in main.js but missing in en.ftl"
done
# prefixed key families built dynamically in JS
for prefix in state- kind- proto- port- locale-name-; do
  grep -qE "^${prefix}[a-z0-9-]+ = " "$EN" || err "no keys found for dynamic family '$prefix'"
done

# --- 3. key parity across locales ---------------------------------------------
key_list() {
  grep -E '^[a-z][a-z0-9-]* = ' "$1" | sed -E 's/ = .*//' | sort
}
en_keys=$(key_list "$EN")
[ -n "$en_keys" ] || err "en.ftl has no keys"
for f in locales/*.ftl; do
  [ "$f" = "$EN" ] && continue
  if ! diff <(echo "$en_keys") <(key_list "$f") > /dev/null; then
    err "key set mismatch: $f vs en.ftl"
    diff <(echo "$en_keys") <(key_list "$f") | head -20 >&2
  fi
done

# --- 4. no multiline continuations ---------------------------------------------
if grep -qE '^[[:blank:]]+' locales/*.ftl; then
  err "FTL files contain indented lines (multiline continuations are not used in this repo)"
fi

if [ "$fail" -ne 0 ]; then
  echo "i18n check FAILED" >&2
  exit 1
fi
echo "i18n check: OK"
