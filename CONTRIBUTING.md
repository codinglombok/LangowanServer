# Contributing to LangowanServer

Thank you for wanting to contribute. This project is driven by an unusual
but strict discipline — **milestones with an audit trail** — and by honesty
rules that keep the docs, the code and reality aligned. Read this once; it
will save both of us a review round.

## The ground rules

1. **Milestone scope is frozen.** Work lands against a milestone listed in
   `docs/roadmap.md`. If your change belongs to a future milestone, either
   open an issue referencing that milestone or land it as a clearly-marked
   non-milestone PR (fix/docs/ci).
2. **No faked functionality.** Unimplemented features return explicit
   errors (`unimplemented!("tech_debt #N")` tied to a numbered entry in
   `docs/tech_debt.md`) and UI for them is visibly disabled with the
   tech-debt tooltip. CI enforces the reference integrity.
3. **All UI strings are translation keys.** No raw strings in
   `crates/app/ui`; new keys go into `locales/en.ftl`, `locales/id.ftl`,
   and every other locale file, plus the key lists in
   `crates/core/src/i18n.rs` (see `docs/i18n.md`).
4. **Decisions are recorded.** Anything that changes architecture, schemas,
   scope or workflow gets a row in `docs/decision.md` and, when it deserves
   full reasoning, an ADR under `docs/adr/`. ADRs are immutable once
   accepted — supersede, don't edit.
5. **Session logs are append-only.** Milestone commits carry `[M<N>]` in
   the subject and reference a log file in `logs/` (rules in
   `docs/execution-guide.md`). Never rewrite committed logs.

## Development setup

Follow `docs/build-from-source.md` for your OS (Rust stable ≥ 1.77; Linux
needs the webkit2gtk-4.1 stack for the desktop shell). Then verify locally
exactly what CI will run:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

If you touch platform-specific code, add the cross-target checks:

```bash
cargo check -p langowanserver-core -p langowanserver-services \
  -p langowanserver-cli --target x86_64-pc-windows-msvc
cargo check -p langowanserver-core -p langowanserver-services \
  -p langowanserver-cli --target aarch64-apple-darwin
```

CI runs on windows / macos-x64 / macos-arm64 / linux. If your change can
only be verified on an OS you don't have, say so plainly in the PR —
reviewers will run it; do not claim verification you did not do.

## Code style

- Library crates: `thiserror` typed errors; boundary crates: `anyhow`.
- No `unwrap()` outside tests; no panics in library code paths.
- Blocking I/O stays off async runtimes (`spawn_blocking` in the app).
- Writes to user config/stack files are transactional (temp file + rename)
  with timestamped backups — reuse `Stack::save`'s pattern.
- Process control goes through the `ServiceController` trait; platform code
  lives in `platform_unix.rs` / `platform_windows.rs` only.
- Comments explain *why*; names explain *what*; docs explain *both*.

## Pull requests

- Use the PR template (`.github/PULL_REQUEST_TEMPLATE/`) — the checklist
  mirrors the honesty and i18n rules.
- Keep PRs scoped: one concern per PR. Milestone PRs reference the
  milestone; plugin-manifest PRs use the dedicated template.
- Every PR must keep the guards green: `check_audit_trail.sh`,
  `check_i18n.sh`, `check_tech_debt_refs.sh` (all under
  `.github/scripts/`).

## Reporting bugs

Use the bug report template. Include **real** output — verbatim command
results, not paraphrases. If the bug touches service control, include the
service's `process.start` definition from your stack file.

## Proposing features and plugins

- Features: issue with the feature template; check the roadmap and
  tech-debt ledger first — a match there moves the discussion faster.
- Plugins: manifest-only, reviewed like security patches (they are the
  security boundary — see ADR-0005). Use the plugin_proposal issue first if
  the design is not obvious.

## Code of conduct

The [Contributor Covenant v2.1](CODE_OF_CONDUCT.md) applies everywhere in
this project's spaces.

## Licensing

By contributing, you agree your contributions are dual-licensed
`MIT OR Apache-2.0` under the terms of `LICENSE` — without extra terms
(Apache-2.0 §5 wording applies).
