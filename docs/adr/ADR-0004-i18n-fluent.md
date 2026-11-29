# ADR-0004: i18n via Project Fluent (fluent-rs)

- Status: accepted
- Date: 2026-11-27
- Deciders: project maintainers (M0 session)
- Related: D-004, D-010, D-011 in `docs/decision.md`, `docs/i18n.md`, `crates/core::i18n`

## Context

The charter: i18n from day one, Fluent or rust-i18n, default locale `en`,
twelve seed locales, **all UI strings via translation keys — zero hardcoded
strings, enforced by CI**. Desktop UI (Tauri) plus, later, potentially
translatable CLI/diagnostic text.

## Options considered

| Option | Strengths | Weaknesses (for us) |
| --- | --- | --- |
| **Fluent (`fluent` crate)** | W3C-adjacent spec with real syntax: placeholders, selectors (plurals/gender later), per-locale fallback; FTL files are translator-friendly and diff-able; used by Firefox/Mozilla tooling | Slightly more machinery than key-value maps; grammar quirks (no dotted ids) need conventions |
| `rust-i18n` | Trivial: YAML/CSV maps, `t!` macro, locale autoload | No pattern/punctuation rules; plurals handled ad hoc; embedding formats diverge across languages; weaker tooling ecosystem for translators |

## Decision

**Project Fluent** via the `fluent` + `unic-langid` crates, with these M0
conventions (all CI- or test-enforced):

1. **Locales:** twelve seed locales ship in M0 — `en` (default) and `id`
   written and reviewed for M0; `es`, `fr`, `de`, `pt-BR`, `zh-CN`, `ru`,
   `ja`, `ko`, `ar`, `hi` ship machine-drafted (key-complete, unit-tested,
   CI-verified) pending native review in M8 (tech_debt #9). Files live at
   the workspace root `locales/<lang>.ftl` and are compiled in with
   `include_str!` — no runtime file dependency, works from any install
   layout. Arabic switches the frontend to right-to-left.
2. **Dash-separated keys, no dots.** Fluent's grammar has no dotted message
   ids (`dash-stack-line`, not `dash.stack.line`) — discovered empirically
   in M0 when dotted keys parsed as junk. Convention documented in
   `docs/i18n.md`.
3. **One message per line** (no FTL line continuations) — keeps the
   key-parity checks simple and diffs clean; enforced by a unit test that
   rejects indented continuation lines.
4. **Rust-side resolution only.** The frontend never sees FTL syntax:
   - `STATIC_KEYS` (no placeholders) resolve into a plain string bundle
     applied to `data-i18n` attributes;
   - dynamic messages (`msg-started` with `{$id}`/`{$pid}`) are formatted
     in Rust with `Translator::message_with` and sent as finished strings.
   A unit test guarantees no static key contains `{$`.
5. **Parity enforcement:** `ALL_KEYS` (in `crates/core/src/i18n.rs`) must
   equal the `en.ftl` key set; every locale file must match `en`; every key
   must resolve in every locale. Checks: unit tests + `.github/scripts/check_i18n.sh`
   (parity, no raw UI strings in HTML, data-i18n key coverage).
6. **CLI stays English in M0** (decision D-009) — localization applies to
   UI strings; revisited if the CLI grows user-facing surfaces.
7. **Missing-key fallback:** primary locale → `en` → key itself; parity
   checks make the fallback a safety net, not a crutch.

## Consequences

- Translators work on one flat file per language with spec-grade
  placeholders; ICU pluralization/selectors are available later without
  migration (FTL supports them natively).
- Key renames touch: FTL files + `ALL_KEYS`/`STATIC_KEYS` + UI attributes —
  three places, all CI-checked, drift impossible to merge silently.
- `fluent` bundles are built per call (files are tiny, construction is
  cheap) so no `Send`/`Sync` constraints leak into app state; measured cost
  is negligible for a dashboard refresh.
