<!-- PR checklist — see CONTRIBUTING.md for the full workflow.
     Milestone commits must carry [M<N>] in the subject and their session
     log in logs/ (docs/execution-guide.md). -->

## What does this PR do?

<!-- One paragraph: what changes and why. Link issues with "Fixes #n". -->

## Milestone scope

- [ ] This PR belongs to milestone M<fill in> and stays inside its frozen scope (docs/roadmap.md)
- [ ] Not milestone work (fix/docs/ci) — fine, say so above

## Honesty checks

- [ ] No faked functionality: anything not implemented errors explicitly and appears in docs/tech_debt.md as `unimplemented!("tech_debt #n")`
- [ ] UI that shows unimplemented features is visibly disabled with the tech-debt tooltip
- [ ] Reality is stated in tests/docs, not assumed

## Verification (CI re-runs these)

- [ ] `cargo fmt --all -- --check` clean
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` clean
- [ ] `cargo test --workspace` green (skip-if-absent guards respected)
- [ ] Platform-specific code: `cargo check --target <x86_64-pc-windows-msvc | aarch64-apple-darwin>` for the affected targets

## i18n

- [ ] All UI strings go through locales/*.ftl via crates/core i18n (no raw strings in crates/app/ui)
- [ ] New keys added to ALL_KEYS/STATIC_KEYS and **every** locale file; `bash .github/scripts/check_i18n.sh` passes

## Docs

- [ ] docs/ updated where behavior or plans changed (decision.md rows for decisions, tech_debt.md for deferred work, changelog.md under [Unreleased])
- [ ] If this PR adds/changes a decision, an ADR or a decision.md row accompanies it
