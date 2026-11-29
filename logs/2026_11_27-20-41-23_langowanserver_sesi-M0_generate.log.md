# LangowanServer — M0 session log (restore & re-verification session)

- Timestamp: 2026-11-27 20:41 UTC (session window ≈ 20:05–20:45 UTC)
- Timezone: UTC
- Milestone: M0 (foundation) — **already shipped in session 1**; this session
  executed the M0 milestone prompt as a restore + full re-verification pass,
  per the bootstrap rule "do not redo finished milestones" (no new scope, no
  new features).
- Prompt pack: M0-v1 (2026-11-27)
- Commit before: `d3f954b` (`docs(M0): French dashboard screenshot, README
  grid now 8 locales`) — the state restored from the uploaded snapshot
- Commit after: `d3f954b` unchanged for product code (zero product-code
  changes this session); this log + index row are committed in the following
  `chore(logs)` commit, same as the session-1 convention
- Environment: Linux sandbox (recycled since session 1 — working copy and
  toolchain wiped); restored from the owner-provided snapshot tarball
  `langowanserver-m0-with-git (1).tar.gz` which **includes `.git`** (the
  lesson from session 1's Addendum 3 was applied by the owner). Rust stable
  1.100.1 (rustup, toolchain now installed OUTSIDE the repo at
  `/home/z/my-project/toolchain` so `git status` stays clean); targets
  `x86_64-pc-windows-msvc` + `aarch64-apple-darwin` added for cross-checks.
  No webkit2gtk/gtk system libraries, no root — same constraints as
  session 1.

## Work done

1. **Repo restore.** Extracted the owner-provided tarball (490 entries) to
   the working directory. Git history present: 3 commits
   (`3c4bdf2` recovered snapshot → `afd59b1` owner/repo-home + screenshots →
   `d3f954b` French screenshot). Working tree clean. `logs/index.md` and the
   session-1 log intact.
2. **Bootstrap reading.** README.md, docs/roadmap.md, docs/decision.md,
   docs/tech_debt.md, docs/changelog.md, docs/execution-guide.md read in
   full; `git log --oneline -20` run; repo state reported in 5 lines.
3. **Toolchain re-install** (sandbox recycle): rustup stable 1.100.1 +
   rustfmt + clippy + both cross-target std libs. Placement moved outside
   the repo so the tracked tree stays pristine (session 1 used a
   project-local RUSTUP_HOME inside the repo directory; not repeated).
4. **Full M0 verification loop re-run** on the restored copy — all green,
   verbatim output below: fmt, clippy `-D warnings` (app excluded — no
   webkit in sandbox, CI compiles it), 47/47 tests, cross-target checks for
   Windows/macOS targets, all three guard scripts, CLI smoke cycle
   (status → start → running(pid) → stop → stopped), explicit CLI error
   paths (exit 1 for disabled-service start, double start, unknown service,
   stop-when-stopped), `node --check` on the UI JS.
5. **Name availability re-check** (M0 prompt requirement, re-verified):
   crates.io `langowanserver` / `lsrv` / `langowanserver-core` → HTTP 404
   (free; first attempt without a User-Agent returned 403 — crates.io
   requires UA, retried with one); GitHub search → 1 hit =
   `codinglombok/LangowanServer`, size 0, stars 0 (the owner's canonical
   empty repo — same result as session 1, honestly reported again: name not
   fully free on GitHub, free on crates.io).
6. **Browser re-verification of the dashboard** (headless Chrome via
   agent-browser, demo mode over HTTP from the repo root — `file://` does
   not resolve the demo FTL fetches, as documented in the code):
   - en: title "LangowanServer — Dashboard"; tabs Dashboard / Config
     (planned) [disabled] / Install (planned) [disabled] / Plugins
     (planned) [disabled] / About; 12-locale combobox; demo banner; three
     demo cards; zero page errors.
   - Locale switch (change event → switchLocale): `id` → lang=id,
     "Konfigurasi"/"Dasbor"; `ar` → lang=ar, dir=rtl, "لوحة التحكم";
     `zh-CN` → lang=zh-CN, 仪表板 / 配置（已规划）/ 安装（已规划）/
     插件（已规划）/ 关于; `hi` → "डैशबोर्ड"; `ja` → "ダッシュボード".
   - Demo Start button flips state to running (state machine + re-render
     loop work).
   This UI code is bit-identical to the screenshot-verified session-1 state
   (product code untouched since `3c4bdf2`), so session 1's eight
   screenshots remain valid; this session adds text-level re-verification.
7. **Test-harness lessons recorded honestly (NOT product bugs):**
   - The sandbox kills background processes (even `setsid`+`nohup`) between
     tool calls — server + browser checks must run in one call; a mid-test
     server death produced a transient "Failed to fetch" that initially
     looked like a UI bug. Root-caused via server log + curl before any
     product conclusion.
   - `agent-browser select` fired the combobox change but the re-render
     check raced it; direct promise-awaited `switchLocale()` evals gave
     deterministic results (all green).
8. **No product-code changes.** Nothing in `crates/`, `docs/`, `.github/`,
   `locales/`, `about/`, `manifests/`, `plugins/` was modified this session
   — verified with `git status --short` before writing this log. The only
   files touched are this log and `logs/index.md`.

## Files added / changed / deleted

- Added: 1 — `logs/2026_11_27-20_41_23_langowanserver_sesi-M0_generate.log.md`
- Changed: 1 — `logs/index.md` (one new row, session 2)
- Deleted: 0

## Real test output

```
$ cargo fmt --all -- --check
FMT OK

$ cargo test --workspace --exclude langowanserver-app   (non-empty suites)
test result: ok.  3 passed; 0 failed; 0 ignored; ... (langowanserver-cli)
test result: ok. 34 passed; 0 failed; 0 ignored; ... (langowanserver-core)
test result: ok. 10 passed; 0 failed; 0 ignored; ... (langowanserver-services)
→ 47 passed, 0 failed

$ cargo clippy -q --workspace --exclude langowanserver-app --all-targets -- -D warnings
CLIPPY EXIT: 0

$ cargo check -q -p langowanserver-core -p langowanserver-services -p langowanserver-cli --target x86_64-pc-windows-msvc
WIN EXIT: 0
$ cargo check -q -p langowanserver-core -p langowanserver-services -p langowanserver-cli --target aarch64-apple-darwin
MAC EXIT: 0

$ bash .github/scripts/check_audit_trail.sh
audit-trail check: OK
$ bash .github/scripts/check_i18n.sh
i18n check: OK
$ bash .github/scripts/check_tech_debt_refs.sh
referenced ids: 10 11 12 13 14
tech-debt check: OK
```

CLI smoke run (real output, restored copy):

```
$ ./target/debug/langowanserver --stack /tmp/lgws-restore.toml status
Stack `example` — 2 service(s)
  demo-fpm      php-runtime   unknown                 ports: - (disabled)
  demo-sleeper  tool          stopped                 ports: 8080/tcp=free
$ ./target/debug/langowanserver --stack /tmp/lgws-restore.toml start demo-sleeper
started `demo-sleeper` (pid 4635)
$ ./target/debug/langowanserver --stack /tmp/lgws-restore.toml status
  demo-sleeper  tool          running (pid 4635)      ports: 8080/tcp=free
$ ./target/debug/langowanserver --stack /tmp/lgws-restore.toml stop demo-sleeper --timeout 5
stopped `demo-sleeper`
$ ./target/debug/lsrv --version
langowanserver 0.1.0
```

Error paths (real output; exit codes checked):

```
$ lsrv start demo-fpm   → error: service `demo-fpm` has no process definition
                          and cannot be controlled in plain-process mode (exit 1)
$ lsrv start demo-sleeper (twice) → second run: already-running error (exit 1)
$ lsrv start no-such    → error: no service `no-such` in stack `example`
                          (available: demo-fpm, demo-sleeper) (exit 1)
$ lsrv stop demo-fpm    → error: service `demo-fpm` is not running (exit 1)
```

Name availability (real API output):

```
crates.io (with UA) → langowanserver: 404, lsrv: 404, langowanserver-core: 404 → FREE
GitHub API → total_count: 1 → codinglombok/LangowanServer (size: 0, stars: 0)
```

Browser verification (headless Chrome, demo mode, real eval output):

```
load → zero page errors; tabs: Dashboard / Config (planned) [disabled] /
       Install (planned) [disabled] / Plugins (planned) [disabled] / About;
       combobox lists all 12 locales; demo banner visible
switchLocale('id')    → "id | Konfigurasi | Dasbor"
switchLocale('ar')    → "ar / rtl | لوحة التحكم"
switchLocale('zh-CN') → lang zh-CN; tabs 仪表板 / 配置（已规划）/
                        安装（已规划）/ 插件（已规划）/ 关于
switchLocale('hi')    → "hi | डैशबोर्ड"
switchLocale('ja')    → "ja | ダッシュボード"
demo Start click      → card state renders "running"
```

## Reality report

**(a) What truly works and how it was verified**

- Everything session 1 shipped is intact on the restored snapshot and
  re-verified end-to-end this session: 47/47 tests, clippy `-D warnings`
  clean, fmt clean, Windows+macOS cross-target checks pass, all three CI
  guards green, CLI drives real processes through the full lifecycle with
  honest error paths, and the dashboard renders/switches locales (id, ar
  RTL, zh-CN, hi, ja) in a real browser with zero page errors.
- The repository's audit trail is whole: session-1 log + index row
  survived the sandbox recycle because the owner's snapshot included both
  `.git` and the log files; this session adds its own log + index row.

**(b) What is partial**

- Same as session 1 (unchanged, no new partials): `crates/app` compiles in
  CI but not in this sandbox (no webkit2gtk, no root); tray labels are
  startup-frozen (#5); CLI has no `restart` (#2); PID-reuse undetected
  (#3); port probing loopback-only (#4).
- This session re-verified UI via browser demo mode only — the Tauri
  shell itself still needs its first real CI run to be fully proven.

**(c) What is missing**

- Nothing new is missing. All session-1 gaps stand as ledger entries:
  native controllers (#1), downloader (#10), config editors (#11), plugin
  registry (#12), project scaffolding (#13), AI assistant (#14), runtime
  manifests, installers (#7), Linux aarch64/universal macOS CI (#8),
  native review of ten machine-drafted locales (#9), GUI e2e tests (#6).
- GitHub-side CI execution still unverified (no push access from the
  sandbox) — workflows are code-reviewed + guard scripts run locally.

**(d) The next 3 milestones in order**

1. **M1 — Config editing + manifest format v1**: transactional editors for
   httpd.conf/nginx.conf/php.ini/my.cnf (tech_debt #11), manifest v1 for
   the 8 runtimes with CI validation, CLI `restart` + `--json` (#2), SCM/
   launchd/systemd detection spike (#1 spike). Docs skeleton drafted
   BEFORE feature code (session-1 Addendum 2 lesson).
2. **M2 — Downloader + install panel**: fetch/SHA-256-verify/extract
   pipeline (#10), install panel UI enabled, PID-reuse protection (#3),
   port-probe improvements (#4), native controllers graduate (#1).
3. **M3 — Real web stack control**: Apache/Nginx/PHP from downloaded
   distributions, per-project PHP switch, locale-reactive tray (#5),
   per-service event log (#17), GUI e2e tests in CI (#6).

## Decisions (mirror to docs/decision.md)

None — verification-only session, zero product changes. (Operational note,
not a product decision: the Rust toolchain now lives outside the repo tree
so the tracked workspace stays pristine; recorded here so future sessions
in recycled sandboxes repeat it.)

## Tech-debt entries (mirror to docs/tech_debt.md)

None opened, none closed, none modified. Ledger stands at #1–#17, all open.

## Deviations from the prompt

1. **No new M0 work was performed** — the milestone prompt re-issued for
   this session is M0, but M0 shipped in session 1 and the bootstrap rules
   forbid redoing finished milestones. This session therefore executed the
   M0 checklist as verification (fmt/clippy/tests/cross-targets/guards/
   smoke/UI), restored nothing (snapshot was complete), and changed no
   product code. This is the "rarely, a follow-up session fixes its own
   milestone; the log says so" case from the execution guide — here the
   follow-up found nothing to fix and says so.
2. **Snapshot restore source**: the working copy came from the
   owner-provided tarball (which includes `.git`) instead of a fresh clone
   — the sandbox has no push/pull access to the canonical GitHub home, so
   the tarball is the only transport. Recorded for reproducibility.
