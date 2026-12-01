# LangowanServer — M2 session log

- Timestamp: 2026-11-29 22:00 UTC (UTC+0)
- Milestone: M2 — real service control per OS
- Prompt pack: M2-v1
- Commit before: `0e19a7b` (chore(logs): M1 session log + index row)
- Commit after: `e42f131` (feat(M2): native service control per OS … [M2]),
  followed by the audit-trail commit that carries this file
- Environment: Linux sandbox (kernel 5.10), Rust `cargo 1.100.1` /
  `rustc 1.100.1` (stable, minimal profile + rustfmt/clippy + cross targets
  `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`). The sandbox was
  recycled several times during the session: the repo was restored from the
  M1 snapshot tarball (`langowanserver-m1-with-git.tar.gz`, git history
  verified at `0e19a7b`, testdata checksums identical) and the Rust
  toolchain reinstalled twice. `crates/app` cannot compile here (no
  webkit2gtk-4.1 system libraries) — verified in CI only, same as M0/M1.

## Work done

Executed the M2 milestone prompt exactly (scope: real service control per
OS; no re-planning, no scope invention):

1. **Windows SCM + UAC (scope 1)** — `crates/services/src/native/windows.rs`:
   `sc.exe create/delete/start/stop/query/queryex` with service names
   prefixed `langowanserver-`; privileged operations run through PowerShell
   `Start-Process -Verb RunAs -Wait -PassThru` (per-action UAC consent, exit
   1223 = "prompt declined", stdout captured in the error); state mapping
   from `sc query` output (`STATE : <n> <WORD>` →
   running/stopped/starting/stopping, PAUSED→unknown, exit 1060 = not
   installed); pid from `sc queryex` only for the last-resort
   `taskkill /PID <pid> /T` (then `/T /F`) tree kill. Pure builders/parsers
   (`windows_quote_arg`, `bin_path_value`, `build_sc_create_args`,
   `build_elevated_powershell_args`, `parse_sc_query`,
   `parse_sc_queryex_pid`) compile and are unit-tested on every CI OS.
   **The ADR lands as `ADR-0006`** — the prompt said "new ADR-0004", but
   ADR-0004 (i18n Fluent) and ADR-0005 exist since M0 (deviation logged
   below).
2. **macOS launchd user agents (scope 2)** —
   `crates/services/src/native/macos.rs`: plist generation
   (`build_plist` with XML escaping, RunAtLoad/KeepAlive = false) under
   `~/Library/LaunchAgents`, label `io.github.codinglombok.langowanserver.<id>`,
   lifecycle via `launchctl bootstrap/bootout gui/$UID`,
   `kickstart`, `kill TERM/KILL`; state from `launchctl print`
   (`parse_launchctl_print`). System-level daemons documented out of scope
   for v0.x in ADR-0006 (user scope is reversible without root and matches
   per-user dev stacks).
3. **Linux systemd user units + plain fallback (scope 3)** —
   `crates/services/src/native/linux.rs`: unit generation (`build_unit`:
   ExecStart with systemd quoting incl. `%%` specifier escaping,
   WorkingDirectory, `Environment=`, append-mode stdout/stderr into the
   service log file, TimeoutStopSec=45) under
   `~/.config/systemd/user/langowanserver-<id>.service`;
   `systemd_user_available()` requires `/run/systemd/system` +
   `XDG_RUNTIME_DIR` + `systemctl --user is-system-running` exit 0/1;
   without it, state/start/stop automatically delegate to the M0
   `PlainProcessController` (`plain-fallback` backend) while
   install/uninstall answer with an explicit `NoNativeBackend` error;
   `LANGOWANSERVER_FORCE_PLAIN=1` forces the fallback everywhere.
4. **Port conflict detection with owning pid + next free port (scope 4)** —
   `crates/services/src/portprobe.rs`: Linux parses
   `/proc/net/{tcp,tcp6,udp,udp6}` (LISTEN-only for TCP) and maps socket
   inodes through `/proc/<pid>/fd` reads plus `/proc/<pid>/comm` for the
   process name (no external tool, IPv6 included); macOS `lsof`, Windows
   `netstat -ano` parsers (unit-tested everywhere, live path documented);
   `PortUsage::{Free, InUseBy, InUseUnknown, PermissionDenied}` — privileged
   ports are no longer mis-detected as free (core of tech_debt #4 closed);
   `find_free_port` suggests the next free port; `status` renders
   `8080/tcp=in-use by pid 4711 (nginx) → suggest 8081`.
5. **Graceful stop (scope 5)** — SIGTERM → bounded caller-configured wait →
   SIGKILL per backend: `systemctl kill --signal=SIGTERM --kill-whom=all`
   then SIGKILL; `launchctl kill TERM` then `KILL`; Windows `sc stop` then
   `taskkill /PID <pid> /T` then `/T /F` (last resort only); plain mode
   keeps the M0 semantics. Windows `stop` also changed from a bare
   `TerminateProcess` to the tree kill as the final step.
6. **Service-action event log (scope 6)** —
   `crates/services/src/events.rs`: `ServiceEvent` (ts/service/action/
   backend/outcome/detail) + `EventLog` = in-memory ring (cap 500) mirrored
   to append-only JSONL `<run_dir>/service-events.jsonl` (one-shot rotation
   to `.old` at 256 KiB; corrupt lines skipped on read; recording is
   best-effort and never breaks control). Both controllers record
   install/uninstall/start/stop including failures (`restart` = its stop +
   start pair). The desktop app shares one `EventLog` per run dir (ring =
   the in-app buffer, served via the new `service_events` Tauri command);
   the CLI reads the JSONL with `langowanserver logs --events [--lines N]
   [--service <id>]`.
7. **Stack schema + deferral** — `core::stack`: services gain
   `management = "native"` (default plain) and `runtime = <manifest id>`
   (validated against `ID_PATTERN`; new `CoreError::InvalidRuntimeId`);
   PostgreSQL/MongoDB are refused by the native controller with
   `ServicesError::RuntimeDeferred` (tech_debt #21, M5) — dashboard cards
   for those runtimes render disabled with a translated tooltip.
8. **CLI** — controller resolution per service management mode; new
   `service install|uninstall <svc>` subcommands (plain-managed services
   get an explicit "add management = \"native\"" error, fallback mode
   refuses install loudly); `logs` gains `--events` (service argument now
   optional); `status` marks native services
   (`[native]` / `[native → plain-fallback: <reason>]`), shows
   `running (via <backend>)` for native-managed processes and the rich port
   lines.
9. **Desktop dashboard** — `crates/app`: `Controllers` resolver
   (plain/native), shared `EventLog` in `AppState`, `service_events`
   command (ring first, JSONL tail when the app just started), cards gain
   `control_hint`/`management_native`, PostgreSQL/MongoDB cards disabled
   with the ledger tooltip; UI activity panel (`events-title`,
   `events-empty`, list rendering, demo-mode mocks); five new FTL keys
   added to all twelve locales (en + id hand-written, ten machine-drafted —
   same convention as tech_debt #9).
10. **Docs** — new `docs/adr/ADR-0006-service-control-per-os.md` (SCM/UAC/
    launchd/systemd approach, rejected alternatives, user-scope rationale)
    and `docs/service-control.md` (per-OS behavior matrix, state mapping,
    per-runtime service-mode notes for Apache/MySQL on Windows, event log
    format, port reporting, and the manual Windows/macOS/Linux test
    checklists); decisions D-019..D-021; tech_debt #1 + #4 closed, #2/#3/
    #18/#20 owner notes updated, #21 + #22 opened; changelog M2 section;
    roadmap M2 marked shipped with acceptance criteria; README status line
    + "What works in M2" + docs table row; `examples/dev-stack.toml` gained
    a commented native-management example.

## Files added / changed / deleted

Added (9): `crates/services/src/events.rs`,
`crates/services/src/portprobe.rs`, `crates/services/src/native/{mod,
linux,macos,windows}.rs`, `crates/cli/tests/cli_m2.rs`,
`docs/adr/ADR-0006-service-control-per-os.md`, `docs/service-control.md`.

Changed (31): `Cargo.lock`; `crates/core/src/{stack,error,i18n}.rs`;
`crates/services/src/{lib,plain}.rs`, `crates/services/Cargo.toml`
(+serde/serde_json); `crates/cli/src/lib.rs`; `crates/app/src/{commands,
main}.rs`; `crates/app/ui/{index.html,main.js,styles.css}`;
`docs/{changelog,decision,roadmap,tech_debt}.md`; `README.md`;
`examples/dev-stack.toml`; `locales/{en,id,es,fr,de,pt-BR,zh-CN,ru,ja,ko,
ar,hi}.ftl` (+5 keys each, 70 → 75).

Deleted (0).

## Real test output

All commands run in this sandbox (toolchain rustc/cargo 1.100.1), verbatim:

```
$ cargo fmt --all -- --check
fmt: clean

$ cargo clippy --workspace --exclude langowanserver-app --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.12s

$ cargo test --workspace --exclude langowanserver-app   (sum of test-result lines)
PASSED: 140 FAILED: 0
```

Per-crate detail (first full run): core 45 (was 43), services 59 (was 18),
cli lib 0 + integration `cli_m1` 5, `cli_m2` 3 (new), `cli_stack` 3,
downloader 8 + 15, config/plugins/projects/aichat 0 — totals match the
M1 baseline 94 + 46 new tests = 140. Fixes during the run (real failures,
not skipped): one i18n unit test caught `card-deferred-hint` wrongly listed
as a STATIC key (it has a `{$runtime}` placeholder → moved to dynamic
keys); three test expectations corrected against verified values (epoch
formatting checked with Python: `1764400000 → 2025-11-29T07:06:40Z`; ring
eviction index; PowerShell ArgumentList spacing).

Guards:

```
$ bash .github/scripts/check_audit_trail.sh
audit-trail check: OK
$ bash .github/scripts/check_i18n.sh
i18n check: OK
$ bash .github/scripts/check_tech_debt_refs.sh
referenced ids: 11 12 13 14
tech-debt check: OK
```

Cross-target checks (M1 precedent: cli/downloader deferred to CI because
rustls→ring needs MSVC/Apple C toolchains absent here):

```
$ cargo check -p langowanserver-core -p langowanserver-services --target x86_64-pc-windows-msvc
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.09s
$ cargo check -p langowanserver-core -p langowanserver-services --target aarch64-apple-darwin
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.11s
```

The windows-msvc cross-check caught two real compile errors in the
Windows-only ops code (`creation_flags` returns `&mut Command`, exit-code
i32/u32 mismatch) — fixed, then `Finished` on both targets.

CLI smoke test with the example stack (real binary, real process):

```
$ langowanserver --stack /tmp/smoke-stack.toml status
Stack `example` — 2 service(s)
  demo-fpm      php-runtime   unknown                 ports: - (disabled)
  demo-sleeper  tool          stopped                 ports: 8080/tcp=free
$ langowanserver --stack /tmp/smoke-stack.toml start demo-sleeper
started `demo-sleeper` (running (pid 15276))
$ langowanserver --stack /tmp/smoke-stack.toml logs --events
2026-11-29T21:58:56Z plain  start     demo-sleeper     ok    — Running
$ langowanserver --stack /tmp/smoke-stack.toml stop demo-sleeper --timeout 10
stopped `demo-sleeper`
$ langowanserver --stack /tmp/smoke-stack.toml logs --events
2026-11-29T21:58:56Z plain  start     demo-sleeper     ok    — Running
2026-11-29T21:58:57Z plain  stop      demo-sleeper     ok    — Stopped
```

Integration tests also proved (in `cli_m2.rs`, CI-exercisable): fallback
`service install` refusal, native-tagged status, port-owner self-detection
(`in-use by pid <own>`), privileged-port `permission-denied`, event-log
truncation via `--lines`, and the PostgreSQL/MongoDB refusal with the
tech_debt #21 message.

## Reality report

(a) **What truly works (verified here)**: the full plain + plain-fallback
service lifecycle through the real CLI binary (status/start/stop, pid files,
graceful stop with timeout, force-kill fallback); per-OS backend selection
with the documented `LANGOWANSERVER_FORCE_PLAIN=1` override; service install
refusal in fallback mode (no silent pretending); PostgreSQL/MongoDB runtime
deferral (typed error + disabled dashboard cards); the service-event ring +
JSONL (record/read/rotate/corrupt-line tolerance, GUI command + CLI
`--events`); port-conflict reporting with owning pid and process name on
Linux (live self-detection in tests), privileged-port explicitness and
next-free-port suggestions; the pure builders/parsers for all three native
backends (unit-tested on Linux CI: sc.exe quoting + UAC command vectors,
sc query/queryex fixtures, plist generation/escaping + launchctl print,
systemd unit generation/quoting + is-active mapping); stack schema
roundtrip with `management`/`runtime`; all CI guards + fmt + clippy +
cross-target compile checks for core/services (Windows/macOS).

(b) **What is partial**: `crates/app` is verified by CI only (no
webkit2gtk in this sandbox — M0/M1 precedent); the app changes are API
-reviewed against the existing patterns and the Tauri command surface
(`service_events` registered in `main.rs`), and the frontend renders the
new keys through the same i18n plumbing CI enforces. The Windows/macOS
*native live paths* (sc.exe/launchctl/systemctl invocations, UAC prompts)
compile cross-checked and their parsers are unit-tested, but no Windows or
macOS process was actually driven from here.

(c) **What is missing / UNTESTED in CI (per the prompt's honesty clause)**:
the Windows SCM install/remove/start/stop with real UAC elevation; the
macOS launchd bootstrap/bootout/kickstart/kill against a real launchd; the
Windows last-resort tree kill of a live service; GUI install/remove buttons
for native registrations (tech_debt #22, M3). Manual test instructions for
all of the above are published in `docs/service-control.md` (Windows:
10-step checklist incl. the UAC-decline path and the suspended-service tree
kill; macOS: 8-step checklist incl. plist path and TERM verification; Linux
systemd desktop). Also still open from the roadmap but *not part of this
prompt pack*: GUI install tab (tech_debt #20 → M3), pid-reuse (tech_debt
#3 → M3), CLI restart (tech_debt #2 → M3), tar.bz2/streaming-xz (tech_debt
#18 → M3).

(d) **Next milestones in order**: M3 — real web stack control (Apache/Nginx/
PHP from downloaded distributions, tray quick actions, stale-pid UX +
per-service event log UI, tauri-driver GUI tests) and the M2 leftovers the
prompt packs did not include (GUI install tab #20, CLI restart #2,
pid-reuse #3, tar.bz2 #18); M4 — database lifecycles (MySQL/MariaDB/
PostgreSQL data-dir bootstrap + ports; SQLite embedded); M5 — plugins +
projects (and the deferred PostgreSQL/MongoDB service control, tech_debt
#21).

## Decisions (mirror to docs/decision.md)

- **D-019** — native service control via OS CLIs (`sc.exe` + per-action UAC
  via PowerShell `Start-Process -Verb RunAs`, `launchctl`,
  `systemctl --user`), user-scope registration only (LaunchAgents /
  systemd user units), Windows SCM as the one elevated case,
  PostgreSQL/MongoDB refused explicitly (ADR-0006). Rationale: unsafe
  vendor FFI that CI cannot execute either loses to pure parsers/builders
  unit-tested on every OS; user scope keeps the lifecycle reversible
  without root.
- **D-020** — service-action events: in-app ring (500) + append-only JSONL
  mirror with one-shot `.old` rotation at 256 KiB; best-effort recording
  that never breaks control; GUI reads the ring, CLI reads the file.
- **D-021** — port ownership via `/proc/net` parsing on Linux (incl. IPv6,
  inode→pid scan), `lsof` on macOS, `netstat -ano` on Windows;
  `PermissionDenied` reported explicitly; `find_free_port` suggestion.

## Tech-debt entries (mirror to docs/tech_debt.md)

- **#1 closed in M2** — native controllers implemented per platform behind
  the trait (Linux + fallback CI-verified; Windows/macOS manual checklists
  in `docs/service-control.md`).
- **#4 closed in M2** — port probing reports the owning pid + name,
  privileged ports explicit, next-free-port suggestion; documented
  degradation ("owner unknown") when the platform tool is absent.
- **#2** status note — owner M3 (prompt packs re-ordered scope twice).
- **#3** status note — owner M3 (M2 pack did not include pid-reuse).
- **#18** status note — owner M3 (M2 pack did not include tar.bz2).
- **#20** status note — owner M3 (M2 pack did not include the GUI install
  tab).
- **#21 new (owner M5)** — PostgreSQL/MongoDB native service control
  deferred; typed refusal + disabled dashboard cards shipped in M2.
- **#22 new (owner M3)** — GUI buttons for `service install/uninstall` of
  native registrations.

## Deviations from the prompt

1. **ADR numbering**: the prompt asked for "a new docs/adr/ADR-0004" for
   the UAC approach. ADR-0004 (i18n Fluent) and ADR-0005 (declarative
   plugins) already existed since M0, so the service-control ADR is
   **ADR-0006** — renumbering existing ADRs would break their references.
   The UAC approach, the launchd user-agent scope decision and the
   "why system-level daemons are out of scope for v0.x" rationale all live
   in ADR-0006 as intended.
2. **Scope not taken from the old roadmap section**: the roadmap's old M2
   section (GUI install panel #20, pid-reuse #3, tar.bz2 #18) was superseded
   by the M2 prompt pack — those items stay open in the ledger with owner
   M3 notes, and the roadmap M2 section now records what the pack actually
   delivered (the shipped state is authoritative, per the guide).
3. **CLI cross-target check deferred to CI** (core/services cross-checked
   locally): the rustls→ring dependency compiles C for the target, which
   needs MSVC/Apple toolchains not present in this sandbox — identical to
   the documented M1 limitation, not hidden.
4. **`restart` events**: the trait's default `restart` calls stop + start,
   so the event log records two events rather than one synthetic
   "restart" row — a deliberate D-020 detail, not missing functionality.
