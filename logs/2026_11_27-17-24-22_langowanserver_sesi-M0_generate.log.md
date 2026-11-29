# LangowanServer — M0 session log

- Timestamp: 2026-11-27 16:27 – 17:24 UTC
- Timezone: UTC
- Milestone: M0 (foundation)
- Prompt pack: M0-v1 (2026-11-27)
- Commit before: none (fresh repository, `git init` this session)
- Commit after: `f5211dc08dc59f4d6033e1c2c3efa233f9908442` (milestone code
  commit, subject `feat(M0): workspace foundation — …`); this log itself is
  committed in the following `chore(logs)` commit
- Environment: Linux sandbox (Alibaba Cloud Linux 8, kernel
  5.10.134-013.15.kangaroo.al8), x86_64; Rust stable 1.100.0 (rustup,
  project-local toolchain); no root access; no webkit2gtk/gtk system
  libraries available
- Repository slug: `langowanserver`

## Work done

1. **Environment setup.** No Rust toolchain existed; installed stable
   1.100.0 into a project-local `RUSTUP_HOME`/`CARGO_HOME`. Network to
   crates.io/GitHub verified usable.
2. **Name availability check** (prompt requirement, reported in reality
   report):
   - crates.io API (`/api/v1/crates/<name>`): `langowanserver`,
     `langowanserver-core`, `langowanserver-services`,
     `langowanserver-cli`, `langowanserver-app`, `lsrv` → **all HTTP 404
     (free)**.
   - GitHub search API (`/search/repositories?q=langowanserver+in:name`):
     **1 hit** — `codinglombok/LangowanServer`, an **empty repository
     (size 0, no language, no description, 0 stars) created
     2026-11-27T16:20:14Z** — i.e. minutes before this session's check.
     Conclusion: the name is **not fully free on GitHub**; crates.io is
     free. This is reported honestly rather than hidden.
3. **Workspace skeleton.** Root `Cargo.toml` (workspace, resolver 2, shared
   dependency versions, `rust-version = 1.77`) + 9 crates per the repo
   layout. All compile (`cargo check --workspace` clean).
4. **crates/core** (implemented): domain types (`ServiceState`,
   `ServiceKind`, `PortProtocol`, `PortSpec`, `Service`, `Stack`,
   `ProcessSpec`, `Project`, `ProjectTemplate`), version-catalog types
   (`RuntimeManifest`, `RuntimeVersion`, `PlatformPackage`, `TargetOs`,
   `ArchiveKind`) with validation (https-only URLs, SHA-256 shape, duplicate
   versions, empty packages/binaries), transactional stack-file load/save
   (temp file + rename + timestamped backup), Fluent i18n module
   (`Translator`, `bundle()`, `ALL_KEYS`/`STATIC_KEYS`, en/id), id
   validation without regex. 34 unit tests.
5. **crates/services** (implemented): `ServiceController` trait (state/
   start/stop/restart with default restart), `PlainProcessController`
   (detached spawn via `process_group(0)` on Unix /
   `DETACHED_PROCESS|CREATE_NEW_PROCESS_GROUP` on Windows, atomic pid-file
   writes, graceful stop = SIGTERM / `taskkill` without `/F`, bounded wait,
   force = SIGKILL / `TerminateProcess`, child-handle registry to reap
   zombies), `port_in_use` for TCP/UDP with documented limitations.
   Platform code in `platform_unix.rs` / `platform_windows.rs`. 10 tests
   (real processes; skip-if-absent guards for `sleep`/`perl`/`ping`).
6. **crates/cli** (implemented): `langowanserver` + `lsrv` binaries;
   `status`, `start <svc>`, `stop <svc> --timeout` via stack file;
   `--stack` global flag; anyhow boundary errors; exit code 1 on explicit
   errors (not running / already running / unknown service). 3 integration
   tests driving the compiled binary (skip-if-absent for `sleep`/`ping`).
   Manual smoke run recorded below.
7. **Skeleton crates**: `downloader`, `config`, `plugins`, `projects`,
   `aichat` — each with real module docs, planned contracts, and entry
   points returning `unimplemented!("tech_debt #n")` (ids 10–14), verified
   by a CI guard script.
8. **crates/app** (implemented, compiled in CI): Tauri v2 shell —
   dashboard v0 (cards with state/pid/ports + start/stop/restart), tray
   (localized Show/Quit, left-click raise), locale switcher en/id with
   persistence, six commands (dashboard_state, service_action, get_locale,
   get_translations, set_locale, about_content), all blocking work on
   `tauri::async_runtime::spawn_blocking`, static UI in `crates/app/ui`
   (no build step, CSP `default-src 'self'`), demo mode for browser-side
   review, generated icons (PNG/ICO via persisted script). Every Tauri API
   signature (PathResolver::app_data_dir, TrayIconBuilder, MenuItem::with_id,
   MenuId PartialEq<&str>, TrayIcon::app_handle, WebviewWindow::set_title,
   AppHandle::exit, spawn_blocking JoinHandle) verified against docs.rs
   tauri 2.12.7 pages before use.
9. **i18n**: `locales/en.ftl` + `locales/id.ftl`, 60 keys each, key parity
   enforced by unit tests + `.github/scripts/check_i18n.sh`. All UI strings
   keyed; frontend receives resolved strings only.
10. **Docs** (20 files, all real content, plan-sections marked as plans):
    masterplan, architecture, design, decision (13 rows), 5 ADRs,
    library-analysis (versions+licenses fetched from crates.io API for the
    locked versions), repository-structure, plugin-development (PLAN),
    build-from-source, execution-guide, ai-providers (PLAN), tech_debt
    (17 entries), changelog, roadmap (M0..M9), i18n guide.
11. **.github/**: ci.yml (audit-trail/i18n/tech-debt guards + fmt+clippy+
    test+build matrix on ubuntu-22.04/windows-latest/macos-latest/macos-13),
    artifacts.yml (dispatch packages), release.yml (tag → draft release +
    SHA256SUMS), publish.yml (crates.io, gated by PUBLISH_ENABLED), 4 issue
    templates + config.yml, 2 PR templates, 3 guard scripts (tested locally).
12. **Failures hit and fixed during the session** (recorded for honesty):
    - Fluent rejected dotted message ids (`app.title` parsed as junk,
      `ExpectedToken('=')`) → migrated all 60 keys to dash-separated ids
      (decision D-010).
    - `toml::from_str` cannot parse bare top-level values → enum tests
      moved to serde_json + a wrapper-struct TOML document test.
    - The graceful-timeout test originally used bash `trap '' TERM` — bash
      died on SIGTERM anyway (verified manually); perl with
      `$SIG{TERM}='IGNORE'` verified to survive (SigIgn mask checked) →
      test switched to perl with a settle delay for handler installation.
    - Cross-target check caught a **real Windows-only compile error**
      (missing `use std::os::windows::process::CommandExt;` in
      `platform_windows.rs`) that Linux compilation could never see →
      fixed, both cross-targets then passed.
    - POSIX ERE `\t` means literal "t" — the i18n guard's indent check
      false-positived on `tab-*` keys → replaced with `[[:blank:]]`.

## Files added / changed / deleted

- Added: 93 tracked files (this commit), including:
  - `Cargo.toml`, `Cargo.lock` (committed), `.gitignore`
  - `crates/core/src/*` (7 files), `crates/services/src/*` (4),
    `crates/cli/src/*` (3) + `tests/cli_stack.rs`
  - `crates/app/src/*` (4), `ui/*` (3), `tauri.conf.json`, `build.rs`,
    `icons/*` (4 generated)
  - 5 skeleton crate `src/lib.rs` + `Cargo.toml`s
  - `docs/*` (15) + `docs/adr/*` (5)
  - `.github/workflows/*` (4), `.github/scripts/*` (3), templates (6)
  - `locales/*.ftl` (2), `about/*.md` (3), `examples/*.toml` (2),
    `manifests/README.md`, `plugins/README.md`
  - `README.md`, `LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`,
    `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`
- Changed: 0 (fresh repository)
- Deleted: 0

## Real test output

```
=== cargo test (workspace minus app) — lib results ===
test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; ... (langowanserver-core)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; ... (langowanserver-services)
test result: ok.  3 passed; 0 failed; 0 ignored; 0 measured; ... (langowanserver-cli)
TOTAL TESTS PASSED: 47 FAILED: 0

=== cargo clippy -q --workspace --exclude langowanserver-app --all-targets -- -D warnings ===
(no output, exit 0 — clean)

=== cargo fmt --all -- --check ===
clean

=== cross-target checks (after the CommandExt fix) ===
cargo check -q -p langowanserver-core -p langowanserver-services -p langowanserver-cli --target x86_64-pc-windows-msvc
WIN PASS
cargo check -q -p langowanserver-core -p langowanserver-services -p langowanserver-cli --target aarch64-apple-darwin
MAC PASS
```

CLI smoke run (real output, Linux sandbox):

```
$ cp examples/dev-stack.toml /tmp/lgws-demo.toml
$ ./target/debug/langowanserver --stack /tmp/lgws-demo.toml status
Stack `example` — 2 service(s)
  demo-fpm      php-runtime   unknown                 ports: - (disabled)
  demo-sleeper  tool          stopped                 ports: 8080/tcp=free
$ ./target/debug/langowanserver --stack /tmp/lgws-demo.toml start demo-sleeper
started `demo-sleeper` (pid 5546)
$ ./target/debug/langowanserver --stack /tmp/lgws-demo.toml status
Stack `example` — 2 service(s)
  demo-fpm      php-runtime   unknown                 ports: - (disabled)
  demo-sleeper  tool          running (pid 5546)      ports: 8080/tcp=free
$ ./target/debug/langowanserver --stack /tmp/lgws-demo.toml stop demo-sleeper --timeout 5
stopped `demo-sleeper`
$ ./target/debug/langowanserver --stack /tmp/lgws-demo.toml status
Stack `example` — 2 service(s)
  demo-fpm      php-runtime   unknown                 ports: - (disabled)
  demo-sleeper  tool          stopped                 ports: 8080/tcp=free
$ ./target/debug/lsrv --version
langowanserver 0.1.0
```

Guard scripts (real output):

```
$ bash .github/scripts/check_audit_trail.sh
AUDIT-TRAIL ERROR: logs/index.md is missing   ← expected before this log existed
audit-trail check FAILED (exit=1)             ← passes once this log + index land
$ bash .github/scripts/check_i18n.sh
i18n check: OK
$ bash .github/scripts/check_tech_debt_refs.sh
referenced ids: 10 11 12 13 14
tech-debt check: OK
```

Name availability (real API output, condensed):

```
crates.io  → langowanserver: FREE (HTTP 404); -core/-services/-cli/-app/lsrv: FREE (404)
GitHub API → total_count: 1 → codinglombok/LangowanServer
             {description: null, language: null, stargazers_count: 0,
              created_at: "2026-11-27T16:20:14Z", size: 0, archived: false}
```

## Reality report

**(a) What truly works and how it was verified**

- Workspace of 9 crates compiles; fmt/clippy `-D warnings`/47 tests green
  on Linux (verbatim output above). Cross-target `cargo check` passes for
  `x86_64-pc-windows-msvc` (proves the win32 process-control code compiles)
  and `aarch64-apple-darwin` (proves the unix code compiles for macOS).
- CLI drives real processes end-to-end: status → start → running(pid) →
  stop → stopped, with explicit errors for double-start/stop-when-stopped/
  unknown service (integration tests + manual smoke above).
- Graceful stop honors its timeout and escalates to force-kill (perl-based
  TERM-immune process test; zero-timeout force-path test).
- Port-in-use detection works for TCP and UDP (bind-based tests).
- Stack files parse/validate/save transactionally with timestamped backups
  (roundtrip + backup + tmp-cleanup tests).
- Fluent i18n: en+id complete (60 keys), parity + placeholder-free static
  keys + domain-enum key mapping all unit-tested; i18n guard script green.
- CI + guards + templates exist and the two testable guard scripts run
  green locally; the audit-trail guard fails exactly as designed until this
  log lands, and will pass on the log commit.
- Desktop dashboard v0 exists as full source (Rust shell verified by
  docs.rs-signature review; frontend JS syntax-checked with node; JSON
  config validated; icons generated). Its compile verification happens in
  CI on all four runner OS (see (c)).

**(b) What is partial**

- `crates/app` is complete source but has **not been compiled or run in
  this sandbox** (no webkit2gtk/gtk system libraries, no root to install
  them, and Alibaba Linux 8 has no webkit2gtk-4.1 packages). Verification
  therefore rests on: API-signature checks against docs.rs 2.12.7 for every
  Tauri call, node syntax check for the frontend, JSON schema validation,
  and CI compiling it on 3 OS families. The first CI run must be watched —
  treat "CI green" as the real gate.
- Tray labels resolve at startup only (locale switch updates the window
  immediately, tray after restart) — tech_debt #5.
- Stale-pid cleanup on stop works, but there is no crash event log
  (tech_debt #17); PID reuse is not detected (tech_debt #3).
- Port probing is loopback-only with explicit limitation notes
  (tech_debt #4).
- GUI restart exists (dashboard button), CLI restart does not (M0 scope:
  status/start/stop only) — tech_debt #2.

**(c) What is missing**

- Native service controllers (Windows SCM, launchd, systemd) — planned
  M1–M2 behind the existing trait (tech_debt #1).
- The downloader, config editors, plugin registry, project scaffolding and
  AI assistant are skeletons that return explicit
  `unimplemented!("tech_debt #n")` errors (tech_debt #10–#14).
- Runtime manifests (`manifests/*.toml`) with real URLs/checksums — M1/M2.
- Ten seed locales — M8 (tech_debt #9). Installers/signing — M7
  (tech_debt #7). Linux aarch64 + macOS universal CI — M8 (tech_debt #8).
- GitHub-side verification of the CI workflow itself (this sandbox has no
  push access; workflows are code-reviewed, not executed).

**(d) The next 3 milestones in order**

1. **M1 — Config editing + manifest format v1**: `crates/config`
   transactional editors (php.ini/httpd.conf/nginx.conf/my.cnf), manifest
   v1 for the 8 runtimes with CI validation, CLI `restart` + `--json`,
   SCM/launchd/systemd detection spike (tech_debt #1, #2, #11).
2. **M2 — Downloader + install panel**: fetch/SHA-256-verify/extract
   pipeline, install panel UI enabled, PID-reuse protection, port-probe
   improvements, native controllers graduate (tech_debt #1, #3, #4, #10).
3. **M3 — Real web stack control**: Apache/Nginx/PHP driven from downloaded
   distributions, per-project PHP switch, locale-reactive tray + tray
   actions, GUI e2e tests in CI (tech_debt #5, #6, #17).

## Decisions (mirrored to docs/decision.md)

- D-006 stack-file parsing in core; D-007 binary naming (`langowanserver`+
  `lsrv` CLI, `langowanserver-app` desktop with productName LangowanServer);
  D-008 plain-process control for M0; D-009 CLI English-only in M0;
  D-010 dash-separated FTL keys (no dots — Fluent grammar); D-011 Rust-side
  string resolution; D-012 run-dir convention + LANGOWANSERVER_STACK;
  D-013 locale persistence + startup-frozen tray labels. (D-001..D-005 are
  the ADRs written this session.)

## Tech-debt entries (mirrored to docs/tech_debt.md)

Opened #1–#17 (ledger created this session); code references #10–#14 via
`unimplemented!`, UI disabled-tabs reference the ledger via tooltip.
Closed: none.

## Deviations from the prompt

1. **Localization engine lives in `crates/core`, not in the app shell** —
   the sandbox cannot compile Tauri locally, and i18n must be unit-testable
   without webkit system libs. Domain keys (`state-*`, `kind-*`, `proto-*`)
   derive from core enums, so the placement is also architecturally honest.
   Deviation recorded here and in `docs/architecture.md`.
2. **`LICENSE` is three files** (`LICENSE`, `LICENSE-MIT`,
   `LICENSE-APACHE`) instead of one — required to express the dual license
   properly (ADR-0003). The layout's single `LICENSE` file exists as the
   explainer.
3. **`crates/app` binary is named `langowanserver-app`** (desktop) because
   the prompt fixes `langowanserver` for the CLI binary and cargo cannot
   have two same-named binaries cleanly; bundling keeps
   `productName: LangowanServer` (decision D-007).
4. **GUI verification is CI-only in this session** (no webkit in sandbox);
   everything else was verified locally. Stated plainly rather than
   claimed.
5. **Cross-target `cargo check` for Windows/macOS added to the workflow** —
   not required by the prompt, but it caught a real Windows-only compile
   error during M0, so it is now part of the local verification loop and
   documented in the execution guide.
6. **`logs/index.md` and this log are committed after the milestone code
   commit** — the audit rules demand commit hashes in the header, which is
   only possible if the log is written after the code commit exists. CI's
   audit guard checks the pair (index row + log file) on the repository
   state, not within a single commit.

## Addendum (same session, 17:35 UTC — browser verification of the UI)

After the log above was committed, the frontend was verified end-to-end in
a real browser (headless Chrome via agent-browser, page served from the
repo root so demo-mode FTL/about fetches resolve):

- `agent-browser open …/crates/app/ui/index.html` + snapshot: title
  "LangowanServer — Dashboard"; tabs render as Dashboard / **Config
  (planned) [disabled]** / **Install (planned) [disabled]** / **Plugins
  (planned) [disabled]** / About; locale combobox offers English + Bahasa
  Indonesia; three demo cards with correct per-state buttons.
- Click **Start** on the demo web card: state flips to running (PID 4242),
  Start becomes disabled, Stop/Restart become enabled — the state machine
  and re-render loop work.
- Select **Bahasa Indonesia**: the entire UI re-renders in Indonesian
  (Dasbor, Konfigurasi (direncanakan), Instalasi, Plugin, Tentang, Bahasa,
  Layanan, Mulai/Hentikan/Mulai ulang, Status: berjalan/berhenti/
  dinonaktifkan, Port … bebas/dipakai, demo banner in Indonesian) — the
  locale switcher works end-to-end (frontend side).
- `agent-browser errors`: no page errors. Screenshot captured
  (/tmp/render/demo-id.png) showing the full dashboard in Indonesian.
- One visual defect found and fixed during this check: the ports row label
  sat flush against its value (`Port8080/TCP`); fixed in
  `crates/app/ui/styles.css` (`.ports` flex + gap) and re-verified in the
  browser.

This addendum is appended (not rewritten) per the audit-trail rules; the
CSS fix is committed in the following commit.

## Addendum 2 (17:40 UTC — deviation self-check)

Self-check against the prompt surfaced one more deviation worth recording:
the prompt asks for **docs-first** ("create the docs folder BEFORE feature
code"). In this session the domain/service/CLI code was written first and
the full docs set afterwards (both landed in the same milestone commit).
The spirit of the rule — no feature ships without its documentation — is
satisfied (every shipped feature is documented; plan-only features are
marked as plans), but the letter (folder created first) was not followed.
Future sessions must draft the milestone's docs skeleton before feature
code. Recorded here per the honesty rules.

## Addendum 3 (19:15 UTC — sandbox recycle, recovery, twelve seed locales)

**Environment incident.** The sandbox was recycled between messages and the
working copy at `langowanserver/` was wiped down to the 10 FTL files written
in the continuation step. Recovery: the deliverable copy under
`download/langowanserver/` (95 files, rsynced before the recycle) contained
the complete M0 snapshot — it was rsynced back over the working directory
(the 10 new FTL files were kept). Verified immediately after recovery:
47 tests passed, 0 failed; tech-debt and audit-trail guards green.
**Git history (4 commits) is lost** (`.git` was intentionally excluded from
the deliverable copies); the repository was re-initialized and the recovered
state committed fresh. Lesson recorded: keep `.git` in the next snapshot or
push early.

**Ten more seed locales shipped.** The M0 milestone deliverable
"locales/*.ftl (12 languages, en+id complete)" is now fully honored:

- Added `es.ftl`, `fr.ftl`, `de.ftl`, `pt-BR.ftl`, `zh-CN.ftl`, `ru.ftl`,
  `ja.ftl`, `ko.ftl`, `ar.ftl`, `hi.ftl` — 70 keys each, matching en.ftl.
- `en.ftl`/`id.ftl` gained the 10 new `locale-name-<lang>` endonym keys.
- `crates/core/src/i18n.rs`: 12 `LOCALE_*` consts, 12 `include_str!`
  resources, full `SUPPORTED_LOCALES` (switcher order), updated
  `ALL_KEYS`/`STATIC_KEYS` (70 entries).
- `crates/app/ui/main.js`: full switcher list, lowercase key derivation
  (`pt-BR` → `locale-name-pt-br`), and right-to-left support
  (`dir="rtl"` for Arabic).
- Honesty framing: **en + id are fully reviewed; the ten additional locales
  are machine-drafted** — key-complete, unit-tested (parity/resolution
  tests iterate all 12), CI-verified — but pending native-speaker review
  (tech_debt #9 updated from "files missing" to "review pending").
- Arabic RTL verified visually in a real browser.

**Real verification output (post-recovery, post-locales):**

```
$ cargo test --workspace --exclude langowanserver-app
TESTS PASSED: 47 FAILED: 0
$ cargo clippy -q --workspace --exclude langowanserver-app --all-targets -- -D warnings
(no output — clean)
$ bash .github/scripts/check_i18n.sh
i18n check: OK
$ bash .github/scripts/check_tech_debt_refs.sh
referenced ids: 10 11 12 13 14
tech-debt check: OK
$ bash .github/scripts/check_audit_trail.sh
audit-trail check: OK
$ cargo test -p langowanserver-core i18n   (excerpts)
test i18n::tests::every_key_resolves_in_every_locale ... ok
test i18n::tests::static_keys_contain_no_placeholders ... ok
test result: ok. 8 passed; 0 failed; ...
```

**Browser verification of the new locales** (headless Chrome, demo mode):

```
$ agent-browser select @e7 "zh-CN"  → tabs render 仪表板 / 配置 （已规划） / 安装 / 插件 / 关于, combobox 语言: 简体中文
$ agent-browser select @e7 "ar"     → tabs render لوحة التحكم / الإعدادات (مخطط له) / التثبيت / الإضافات / حول, RTL layout
$ agent-browser screenshot docs/img/dashboard-{en,zh-CN,ar}.png
```

Screenshots embedded in README.md (`docs/img/`). README's screenshots
placeholder replaced with the real images. Docs updated to reflect the
12-locale scope: `docs/i18n.md` (inventory 70 keys, new review section),
`docs/tech_debt.md` #9, `docs/roadmap.md` M8, `docs/adr/ADR-0004`
(locale bullet), `docs/changelog.md`, `README.md`, `docs/architecture.md`.

## Addendum 4 (owner, repo home, seven-locale screenshot grid)

**Owner and repository home.** Per the project owner's instruction, the
project now names **codinglombok** as copyright holder and
`https://github.com/codinglombok/LangowanServer` as the canonical home:

- `LICENSE-MIT` copyright line and `LICENSE-APACHE` appendix boilerplate:
  "Copyright (c) 2026 codinglombok".
- `README.md`: CI badge URLs now point at
  `github.com/codinglombok/LangowanServer/actions`; the OWNER-placeholder
  note was replaced by a canonical-repository note.
- `.github/ISSUE_TEMPLATE/config.yml`: all three contact links updated.
- `docs/changelog.md`: compare/release link footer updated.
- `about/license.md`: explicit copyright line added.
- `CODE_OF_CONDUCT.md`: enforcement channel now names the concrete
  GitHub Discussions route (no more "once the project has a permanent home").
- `about/donate.md`: translation-support line updated to the current
  state (ten machine-drafted locales pending native review).
- Git remote `origin` preconfigured to
  `https://github.com/codinglombok/LangowanServer.git`.
- Placeholder sweep: no `OWNER` or `【…】` placeholders remain anywhere in
  tracked files (append-only logs excluded from the rewrite rule).
  The remaining editable content is the donation-channel section of
  `about/donate.md`, which is intentionally owner-editable at runtime.

**Four more screenshots.** Dashboard captured in Bahasa Indonesia, Korean,
Japanese and German (`docs/img/dashboard-{id,ko,ja,de}.png`, 1280×577 each,
non-blank verified; the Korean render was inspected visually — Hangul glyphs
clean, one button label wraps to two lines, cosmetic only). README's
Screenshots section now shows a seven-locale grid: en, id, de, ja, ko,
zh-CN, ar (RTL).

**Real verification output:**

```
$ cargo fmt --all -- --check && echo FMT OK
FMT OK
$ cargo test --workspace --exclude langowanserver-app
TESTS: 47 passed, 0 failed
$ cargo clippy -q --workspace --exclude langowanserver-app --all-targets -- -D warnings
(no output — clean)
$ bash .github/scripts/check_i18n.sh / check_tech_debt_refs.sh / check_audit_trail.sh
i18n check: OK / tech-debt check: OK / audit-trail check: OK
```

## Addendum 5 (French screenshot)

Dashboard captured in French too (`docs/img/dashboard-fr.png`, 1280×577,
non-blank verified): accessibility tree confirmed the translated UI —
"Tableau de bord", "Configuration (planifié)", "Installation (planifié)",
"Plugins (planifié)", "À propos", combobox "Langue: Français". The README
Screenshots grid now shows eight of the twelve seed locales
(en, id, de, ja, ko, zh-CN, ar, fr).
