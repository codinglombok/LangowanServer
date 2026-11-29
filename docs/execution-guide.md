# Execution guide — how this repository is driven

This repo is built milestone-by-milestone in dedicated work sessions. This
guide is the operating manual: it defines what a session is, what must be
logged, and what CI enforces. It exists so the project's history is
reconstructable from the repository alone.

## Sessions and milestones

1. **One milestone = one session** (rarely, a follow-up session fixes its
   own milestone; the log says so). Milestone scope is frozen in
   `docs/roadmap.md` before the session starts; the session delivers
   *exactly* that scope — nothing more, nothing less.
2. The milestone prompt (the session's instruction pack) carries a version;
   the session log records it (`prompt-pack` field). The prompt pack for
   M0 is `M0-v1` (2026-11-27).
3. During the session, honesty rules apply: unimplemented features return
   explicit errors and appear in `docs/tech_debt.md`; no faked
   functionality; every claim in the session log is backed by real command
   output.

## Audit trail (append-only, every session)

File name:

```text
logs/YYYY_MM_DD-HH-MM-SS_<project>_sesi-M<N>_generate.log.md
```

- UTC timestamp of session end; `<project>` = repo slug
  (`langowanserver`); `M<N>` = milestone number.
- Size limit ≈ 2000 lines or 1 MB, whichever first. If exceeded, split into
  `…_generate.part2.log.md`, `.part3…` — **never truncate or rewrite** old
  logs. Old logs are immutable history.

Required sections, in order:

1. **Header** — timestamp + TZ, milestone, prompt-pack version, git commit
   before / after.
2. **Work done** — what was actually built, including failures and
   direction changes.
3. **Files added/changed/deleted** — counts and key paths.
4. **Real test output** — verbatim excerpts of `cargo test`/`clippy`/`fmt`
   runs and any manual verification. Never invented; CI re-verifies.
5. **Reality report** — (a) what truly works + how verified, (b) what is
   partial, (c) what is missing, (d) the next 3 milestones in order.
6. **Decisions** — any decision taken this session, mirrored to
   `docs/decision.md`.
7. **Tech-debt entries** — new/changed ledger rows, mirrored to
   `docs/tech_debt.md`.
8. **Deviations** — anything that deviated from the prompt, with reasons.

`logs/index.md` gets **one row per session**: date, session id, milestone,
commit, log file, outcome (one line). A milestone commit missing its log or
index row fails CI (`.github/scripts/check_audit_trail.sh`).

## Commit conventions

- Milestone work: `feat(M<N>): <summary>` or conventional types scoped to
  the milestone; milestone commits are tagged `[M<N>]` in the subject so
  the audit check can tie them to logs.
- Audit-trail commits: `chore(logs): M<N> session log` — commits the log
  that references the milestone commit hash.
- Logs are never edited after commit; corrections happen in the next
  session's log.

## What CI enforces (`.github/workflows/ci.yml`)

| Guard | Script/job | Fails when |
| --- | --- | --- |
| Build + test matrix | windows / macos(arm64) / macos(x64) / linux jobs | fmt, clippy `-D warnings`, tests, or the build breaks on any OS |
| Audit trail | `check_audit_trail.sh` | `logs/index.md` missing rows/files, log files missing required sections, milestone commits without a matching row |
| i18n | `check_i18n.sh` | raw UI strings in `crates/app/ui`, en/id key mismatch, `data-i18n` keys missing from the bundle |
| Tech-debt refs | `check_tech_debt_refs.sh` | `unimplemented!("tech_debt #n")` ids not present in `docs/tech_debt.md` |

## Local verification loop (per session, before the log is written)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
# when platform-specific code changed, add cross-targets:
cargo check -p langowanserver-core -p langowanserver-services \
  -p langowanserver-cli --target x86_64-pc-windows-msvc
cargo check -p langowanserver-core -p langowanserver-services \
  -p langowanserver-cli --target aarch64-apple-darwin
```

`crates/app` needs the desktop system libraries on Linux (see
`docs/build-from-source.md`); environments without them (such as the M0
authoring sandbox) verify the app shell in CI and by API-signature review,
and must say so plainly in the session log's reality report.

## Session log template

```markdown
# LangowanServer — M<N> session log

- Timestamp: YYYY-MM-DD HH:MM:SS UTC
- Milestone: M<N>
- Prompt pack: M<N>-v<k>
- Commit before: <sha|none>
- Commit after: <sha>
- Environment: <OS, toolchain, notes>

## Work done
…

## Files added / changed / deleted
…

## Real test output
```
…
```

## Reality report
(a) … (b) … (c) … (d) …

## Decisions (mirror to docs/decision.md)
…

## Tech-debt entries (mirror to docs/tech_debt.md)
…

## Deviations from the prompt
…
```
