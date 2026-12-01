# Service control (M2) — per-OS behavior, examples and manual test checklist

M2 made service control *real* per OS while keeping one honest contract:
everything behind the `ServiceController` trait in `crates/services`, every
action recorded into the service-event log (ring buffer + JSONL), and
unimplemented paths failing loudly instead of faking success.

| OS | Backend label | Registration | Elevation | State source |
| --- | --- | --- | --- | --- |
| Windows | `windows-scm` | SCM service `langowanserver-<id>` via `sc.exe` | per-action UAC (PowerShell `Start-Process -Verb RunAs`) | `sc query` (see mapping below) |
| macOS | `launchd` | LaunchAgent plist `~/Library/LaunchAgents/io.github.codinglombok.langowanserver.<id>.plist` | none (user scope) | `launchctl print gui/$UID/<label>` |
| Linux | `systemd` | user unit `~/.config/systemd/user/langowanserver-<id>.service` | none (user scope) | `systemctl --user is-active` |
| Linux w/o systemd (containers, WSL1), other unix | `plain-fallback` | — | — | pid file (M0 mode) |

Scope note (M2 prompt honesty clause): **CI exercises the Linux path and the
plain fallback only.** The Windows SCM and macOS launchd live paths are
untested in CI; sections [Manual tests: Windows](#manual-tests-windows) and
[Manual tests: macOS](#manual-tests-macos) are the acceptance checklist.
PostgreSQL/MongoDB service control is deferred to M5 (tech_debt #21): the
native controller refuses them with a typed error and the dashboard cards
render disabled.

## Stack-file configuration

```toml
[service.apache]
display_name = "Apache 2.4"
kind = "web-server"
enabled = true
runtime = "apache"          # which manifest runtime backs this service
management = "native"       # default: "plain" (detached process + pid file)

[service.apache.process]    # required: the native backends register *this* argv
start = ["/opt/httpd/bin/httpd", "-k", "runservice", "-n", "langowanserver-apache"]
```

`management = "native"` services are started/stopped/queried through the OS
backend; `service install` / `service uninstall` (CLI) create/remove the
registration. Plain services behave exactly as in M0.

### Per-runtime service-mode notes (Windows)

`sc create` runs whatever `process.start` contains — runtimes that expect
service-mode flags need them in the argv:

* **Apache** (`httpd.exe`): needs `-k runservice -n <name>`; `binPath=` is
  built by LangowanServer from your argv with standard Windows quoting.
* **MySQL** (`mysqld.exe`): works directly under SCM — `mysqld` detects that
  the SCM started it and initializes accordingly. Pass
  `--defaults-file=<my.ini>` first.
* Anything else: the program must be service-aware (console apps without SCM
  support fail start with SCM error 1053 — an explicit error, not a hang).

On macOS/Linux the registered program is started by launchd/systemd like any
user process; no service-mode flags are needed.

## State mapping

| Backend | Observed | Portable `ServiceState` |
| --- | --- | --- |
| Windows `sc query` | `STATE : 4 RUNNING` | running |
| | `STATE : 1 STOPPED` | stopped |
| | `STATE : 2 START_PENDING` | starting |
| | `STATE : 3 STOP_PENDING` | stopping |
| | `STATE : 7 PAUSED` (no portable peer) | unknown |
| | exit code 1060 (not installed) | unknown |
| macOS `launchctl print` | `state = running` | running |
| | `state = waiting` / `state = not running` | stopped |
| Linux `systemctl --user is-active` | `active` | running |
| | `activating` | starting |
| | `deactivating` | stopping |
| | `inactive` | stopped |
| | `failed` | crashed |

## Graceful stop (scope 5)

SIGTERM → bounded wait (caller timeout) → SIGKILL, per backend:

* Linux: `systemctl kill --signal=SIGTERM --kill-whom=all`, then SIGKILL.
* macOS: `launchctl kill TERM gui/$UID/<label>`, then `launchctl kill KILL`.
* Windows: `sc stop` → wait → `taskkill /PID <pid> /T` → wait →
  `taskkill /PID <pid> /T /F` (the tree kill is the *last resort* per the M2
  prompt; the pid comes from `sc queryex`).
* Plain/fallback: SIGTERM → wait → SIGKILL (M0 semantics, unchanged).

## Service-event log (scope 6)

Every install/uninstall/start/stop records one event (actions may fail —
that is recorded too):

* **In-app ring buffer** (capacity 500) inside the running app; the dashboard
  activity panel reads it via the `service_events` Tauri command.
* **JSONL mirror** at `<stack dir>/.langowanserver/run/service-events.jsonl`
  (rotated once to `.old` at 256 KiB); the CLI reads it with
  `langowanserver logs --events [--lines N] [--service <id>]`.
* Line shape: `2026-11-29T07:06:40Z systemd start    apache ok — pid 42`.

## Port conflict reporting (scope 4)

`status` now reports who owns a port and suggests the next free one:

```text
demo-web  web-server  stopped  ports: 8080/tcp=in-use by pid 4711 (nginx) → suggest 8081
```

* Linux: pure `/proc/net/tcp{,6}` + `/proc/net/udp{,6}` parsing with an
  inode→`/proc/<pid>/fd` scan (no external tool, IPv6 included).
* macOS: `lsof -nP -iTCP:<port> -sTCP:LISTEN` (falls back to
  "owner unknown" when lsof is missing).
* Windows: `netstat -ano -p tcp|udp` parsing.
* Privileged ports that fail binding with `PermissionDenied` are reported as
  `permission-denied` instead of silently "free" (closes the core of
  tech_debt #4).

## Manual tests: Windows

Run from a PowerShell as a normal user (each privileged step must show a UAC
prompt):

1. `cargo build --release -p langowanserver-cli`
2. Prepare an Apache Windows build (`httpd.exe`) under `C:\Apache24` and a
   MySQL build (`mysqld.exe`) — both are official distributions installable
   via `langowanserver install` on a machine with network access.
3. Write a stack file with `management = "native"` services pointing at the
   exes (Apache argv: `C:\Apache24\bin\httpd.exe -k runservice -n
   langowanserver-apache`; MySQL argv: `C:\mysql\bin\mysqld.exe
   --defaults-file=C:\mysql\my.ini`).
4. `langowanserver service install apache` → UAC prompt → accept.
   Verify: `sc query langowanserver-apache` shows the service; Services MMC
   lists "Apache (LangowanServer)" as *Automatic (Delayed), demand start*.
5. `langowanserver start apache` → UAC prompt → `status` shows
   `running (via windows-scm)`; the site answers on its port.
6. `langowanserver stop apache --timeout 30` → `status` shows stopped; `sc
   query` confirms `STOPPED`.
7. Decline-path: run a `service install` again and click **No** on the UAC
   prompt → the CLI must print "the UAC elevation prompt was declined or
   cancelled" and exit non-zero.
8. `langowanserver service uninstall apache` → UAC → `sc query` returns
   error 1060.
9. Last-resort tree kill: start a MySQL service whose `mysqld` spawns
   children, suspend the main process (e.g. via Sysinternals *Process
   Explorer*) so `sc stop` times out → after the configured timeout the CLI
   performs the `taskkill /PID <pid> /T` step (second UAC prompt) and the
   whole tree is gone.
10. `langowanserver logs --events` shows every action above with backend
    `windows-scm`, including the declined-elevation errors.

## Manual tests: macOS

Run as a normal user (no prompts expected — user scope):

1. `cargo build --release -p langowanserver-cli`
2. Install a runtime that ships a macOS binary (e.g. `langowanserver install
   nginx --version 1.30.8`) or point the service at any long-running binary
   (`/bin/sleep 300` is enough for lifecycle testing).
3. Write a stack file with `management = "native"`.
4. `langowanserver service install demo-sleeper` → verify
   `~/Library/LaunchAgents/io.github.codinglombok.langowanserver.demo-sleeper.plist`
   exists and `launchctl print gui/$UID/io.github.codinglombok.langowanserver.demo-sleeper`
   succeeds. Nothing appears in `/Library/LaunchDaemons` (user scope only).
5. `langowanserver start demo-sleeper` → `launchctl print` shows
   `state = running`; `status` shows `running (via launchd)`.
6. `langowanserver stop demo-sleeper --timeout 5` → state leaves `running`;
   verify SIGTERM actually reached the process (start `/bin/sleep` with a
   wrapper that traps TERM and logs).
7. `langowanserver service uninstall demo-sleeper` → the plist is gone and
   `launchctl print` fails (not bootstrapped).
8. `langowanserver logs --events` shows the actions with backend `launchd`.

## Manual tests: Linux with systemd (desktop/WSL2)

The CI matrix covers the container/fallback path; on a systemd desktop the
same steps as macOS exercise the `systemd` backend (unit file under
`~/.config/systemd/user/`, `systemctl --user` state, `journalctl --user`
compatibility). `LANGOWANSERVER_FORCE_PLAIN=1` must switch the backend back
to `plain-fallback` — visible in `status` output.
