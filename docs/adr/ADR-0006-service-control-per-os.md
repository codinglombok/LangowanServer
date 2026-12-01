# ADR-0006: Real service control per OS — SCM via sc.exe + UAC on Windows, launchd user agents on macOS, systemd user units on Linux

- Status: accepted
- Date: 2026-11-29
- Deciders: project maintainers (M2 session)
- Related: D-008/D-019 in `docs/decision.md`, M2 milestone prompt (scope 1–3),
  `docs/service-control.md`, `crates/services/src/native/`

> Naming note: the M2 milestone prompt asked for "a new docs/adr/ADR-0004".
> ADR-0004 (i18n Fluent) and ADR-0005 (declarative plugins) already existed
> since M0, so this ADR takes the next free number, 0006 — recorded as a
> deviation in the M2 session log.

## Context

M0 controls services as plain detached processes (pid files). The M2 prompt
requires *real* service control per OS:

1. Windows: install/remove Apache & MySQL as Windows services via the SCM,
   service names prefixed `langowanserver-`, elevation via UAC, state
   mapping from `sc query`.
2. macOS: launchd plists under `~/Library/LaunchAgents` (user services only).
3. Linux: systemd user units with automatic fallback to plain-process mode
   when systemd is absent (containers, WSL1).

Constraints that shaped the decision: CI runs on Linux and can only exercise
the Linux path plus the plain fallback; the app must stay a normal-privilege
desktop program; PostgreSQL/MongoDB are explicitly deferred to M5.

## Decision

### 1. Drive the OS backends through their command-line tools, not vendor APIs

Windows SCM is driven through `sc.exe` (`create`/`delete`/`start`/`stop`/
`query`/`queryex`), macOS through `launchctl`
(`bootstrap`/`bootout`/`kickstart`/`kill`/`print`), Linux through
`systemctl --user`. The `windows`-crate SCM API was rejected for M2: it adds
unsafe FFI surface that CI cannot execute either, while `sc.exe` output
parsers are pure functions unit-tested on every CI OS. The parsers and
command builders live in `crates/services/src/native/{windows,macos,linux}.rs`
and are compiled on all targets for exactly that reason.

### 2. Windows elevation = per-action UAC through PowerShell

Privileged operations run as:

```text
powershell -NoProfile -NonInteractive -Command
  try { $p = Start-Process -FilePath 'sc.exe'
        -ArgumentList @('create', 'langowanserver-apache', ...) -Verb RunAs
        -Wait -PassThru; if ($p) { exit $p.ExitCode } else { exit 1 } }
  catch { Write-Output ($_.Exception.Message); exit 1223 }
```

Chosen because: the app itself stays unelevated (no `requireAdministrator`
manifest, no permanently elevated process), every privileged action gets an
explicit UAC consent prompt (visible, deniable), and the exit code plus
stdout are captured — 1223 (`ERROR_CANCELLED`) is reported as "the UAC
elevation prompt was declined". Alternatives rejected: an always-elevated
helper service (a permanently privileged listener is a bigger attack surface
than the problem warrants in 0.x) and a hidden scheduled task (obscures the
consent from the user). Known cost: up to two UAC prompts in the worst case
(`sc stop` that times out, then the last-resort `taskkill /PID <pid> /T`).

Service naming: `langowanserver-<service-id>` (SCM), the reverse-DNS label
`io.github.codinglombok.langowanserver.<service-id>` (launchd) and
`langowanserver-<service-id>.service` (systemd user).

### 3. User-scope registration only; system-level daemons are out of scope for v0.x

macOS plists go to `~/Library/LaunchAgents` (never `/Library/LaunchDaemons`),
Linux units go to `~/.config/systemd/user/` (never `/etc/systemd/system`).
Why:

* LangowanServer manages *per-user dev stacks*. A daemon that starts at
  boot for all users is not what a development stack needs, and root
  registration makes uninstall and side-by-side versions strictly harder.
* System-scope installs cannot be tested safely in CI or on a maintainer
  machine without root; user scope keeps the whole lifecycle reversible by
  the same unelevated process that created it.
* Windows is the exception that *needs* elevation (SCM services are
  machine-global by design); there the UAC prompt (decision 2) keeps the
  consent explicit.

### 4. Linux fallback policy

`systemd_user_available()` requires `/run/systemd/system` to exist, a
non-empty `XDG_RUNTIME_DIR`, and `systemctl --user is-system-running` to exit
0 (running) or 1 (degraded). When it fails (Docker/Podman containers, WSL1,
WSL2 without `systemd=true`), start/stop/status automatically delegate to the
M0 `PlainProcessController` (`plain-fallback` backend); install/uninstall
answer with an explicit `NoNativeBackend` error instead of pretending.
`LANGOWANSERVER_FORCE_PLAIN=1` forces the fallback everywhere (documented
escape hatch, also used by tests).

### 5. Graceful stop and deferred runtimes

Stop semantics stay SIGTERM → bounded wait (caller-configured timeout) →
SIGKILL: `systemctl kill --signal=SIGTERM --kill-whom=all` then SIGKILL;
`launchctl kill TERM/KILL`; on Windows `sc stop` first and
`taskkill /PID <pid> /T` (then `/T /F`) only as last resort, against the pid
from `sc queryex`. PostgreSQL and MongoDB service control is refused with a
typed `RuntimeDeferred` error (tech_debt #21, lands in M5); their dashboard
cards render disabled with a tooltip pointing at the ledger.

## Consequences

* Honest CI coverage: Linux (systemd where available + plain fallback) and
  the pure builders/parsers for all OS are exercised in CI; the Windows SCM
  and macOS launchd live paths are **untested in CI** and need the manual
  checklist in `docs/service-control.md`.
* `sc create` runs whatever `process.start` contains; runtimes that need
  service-mode flags (Apache: `-k runservice -n <name>`, MySQL: run
  `mysqld` directly — it detects SCM) are the stack author's responsibility,
  documented with examples in `docs/service-control.md`.
* A `Paused` SCM state has no portable peer and maps to `Unknown`
  (documented mapping in the parser tests).

## Verification of this ADR

Parsers/builders: unit tests in the three `native/*.rs` modules and
`portprobe.rs`. Linux live path: `crates/cli/tests/cli_m2.rs` (fallback
lifecycle + event log). Windows/macOS: manual checklist (see
`docs/service-control.md`).
