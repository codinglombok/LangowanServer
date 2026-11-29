# Architecture

This document describes the crate layout, the data flow between them, and
the design of the two core mechanisms — service control and the plugin
system — as of M0. It links every non-obvious choice to an ADR or a row in
`docs/decision.md`. Sections about milestones M1+ describe the plan, not
shipped features.

## Crate graph

```text
                 ┌────────────────────────────┐
                 │ crates/app (desktop shell) │  Tauri v2, dashboard v0
                 └──────┬──────────────┬──────┘
                        │              │
              ┌─────────▼───┐   ┌──────▼─────────────┐
              │ crates/cli  │   │ other boundary     │
              │ langowanserver + lsrv │   │ crates (M1+):   │
              └──────┬──────┘   │ config, downloader,│
                     │          │ plugins, projects, │
                     │          │ aichat             │
                     │          └──────┬─────────────┘
        ┌────────────▼─────────────────▼──┐
        │ crates/services                 │  ServiceController trait,
        │ (plain-process impl, M0)        │  port_in_use
        └────────────┬────────────────────┘
                     │
        ┌────────────▼──────────────┐
        │ crates/core               │  Stack/Service/ServiceState/
        │ (domain, shared by all)   │  PortSpec/Project/catalog,
        │                           │  i18n (fluent), stack file
        └───────────────────────────┘
```

Dependency direction is one-way: boundary crates → `services` → `core`.
Nothing depends on a boundary crate. `crates/core` is the only crate both
frontends (CLI, GUI) share, which is why stack-file parsing and localization
live there (decision D-006, D-011).

## Crates

| Crate | M0 state | Role |
| --- | --- | --- |
| `core` | **implemented + tested (34 tests)** | Domain: `Stack`, `Service`, `ServiceState`, `ServiceKind`, `PortSpec`, `Project`, version-catalog manifests (`catalog`), stack-file load/save (transactional, timestamped backup), Fluent i18n. |
| `services` | **implemented + tested (10 tests)** | `ServiceController` trait; `PlainProcessController` (detached spawn, pid files, graceful stop with timeout, force kill); `port_in_use`. Windows/Linux paths both compile (cross-checked). |
| `cli` | **implemented + tested (3 integration tests)** | `status`, `start`, `stop` via stack file; binaries `langowanserver` and `lsrv`. |
| `app` | **implemented; compiled in CI** | Tauri v2 shell: dashboard v0, tray, locale switcher, About page; UI in `crates/app/ui` (no build step). |
| `config` | skeleton (`unimplemented!("tech_debt #11")`) | M1: transactional editors for httpd/nginx/php/mysql configs. |
| `downloader` | skeleton (`unimplemented!("tech_debt #10")`) | M2: fetch + SHA-256 verify + extract (ADR-0002). |
| `plugins` | skeleton (`unimplemented!("tech_debt #12")`) | M5: declarative plugin registry (ADR-0005). |
| `projects` | skeleton (`unimplemented!("tech_debt #13")`) | M5: template scaffolding. |
| `aichat` | skeleton (`unimplemented!("tech_debt #14")`) | M9: optional AI assistant backend. |

## Data flow (M0)

1. The user declares services in a **stack file** — `langowanserver.toml`
   (format in `examples/dev-stack.toml`, schema in `core::stack`). The CLI
   defaults to `./langowanserver.toml`; the desktop shell reads
   `$LANGOWANSERVER_STACK` or `<app_data_dir>/langowanserver/stack.toml`
   (decision D-012) and re-reads it on every dashboard refresh, so external
   edits appear without restarting.
2. `Stack::load` parses + validates (unique ids, enabled⇒process, port
   conflicts among enabled services) and fails with typed errors
   (`CoreError`) — the CLI prints them via `anyhow` context, the GUI renders
   a translated stack-error banner.
3. Control flows through **one trait**: `services::ServiceController`
   (`state` / `start` / `stop` / `restart`). M0's implementation is
   `PlainProcessController` (decision D-008):
   - **start** — spawn `process.start` argv detached (own process group on
     Unix via `process_group(0)`; `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`
     on Windows), no inherited stdio, write pid file atomically (temp +
     rename).
   - **state** — pid file + liveness: children spawned by this instance are
     reaped through a handle registry (zombies can't fake "running"); foreign
     pids checked with `kill(pid, 0)` (Unix) / `OpenProcess +
     GetExitCodeProcess` (Windows). Stale pid file ⇒ `Crashed`.
   - **stop** — graceful (`SIGTERM` / `taskkill` without `/F`), bounded wait
     (default 30 s CLI flag), then force (`SIGKILL` /
     `TerminateProcess`), then a short post-kill wait; failure to die is an
     explicit `ForceKillFailed` error. Never unbounded.
   - **restart** — trait default: `stop` then `start`; stopping a stopped
     service is an explicit error, not a silent no-op (honesty rules).
4. **Ports** — `services::port_in_use(port, protocol)` binds loopback and
   reports `AddrInUse`; known limits are tech_debt #4.
5. The GUI never calls blocking APIs on the async runtime: every command
   wraps its work in `tauri::async_runtime::spawn_blocking` (quality bar).
6. **Localization** — `core::i18n` compiles twelve `locales/*.ftl` files
   (en + id reviewed; ten machine-drafted, tech_debt #9) in via
   `include_str!`; the frontend receives resolved strings only (static
   bundle + pre-formatted dynamic messages) — decision D-011.

## Error strategy

- Library crates (`core`, `services`) use `thiserror` typed errors.
- Boundary crates (`cli`, `app`) use `anyhow`/`String` conversion at the
  edge: the CLI prints `error: {chain}` and exits 1; the GUI translates
  *known* errors (`AlreadyRunning`, `NotRunning`, `NoProcessSpec`) into
  localized messages and reports unknown ones as
  `msg-action-failed: {reason}`.
- No `unwrap()` outside tests; the one `unreachable!` in the app shell
  documents a provably-impossible fallback (embedded `en.ftl` is validated
  by unit tests).

## Config-editing rule (in force since M0)

Any write to a user-owned config/stack file is **transactional**: write
`<file>.tmp-<stamp>` in the same directory, `rename` over the target, and
keep a timestamped backup `<file>.bak-<stamp>` of the previous content
(`Stack::save` implements and tests this; `crates/config` will inherit the
helper in M1).

## Plugin system design (plan — ADR-0005)

A plugin is a TOML manifest under `plugins/tools/*.toml` or
`plugins/templates/*.toml`:

- identity (`id`, `display_name`, i18n keys), category;
- per-OS availability;
- optional download (`url`, `sha256`, `archive`) — fetched through the
  downloader pipeline, never executed;
- launch args for *tools* (external executables already on the user's
  machine) with the stack PATH injected, Laragon-style.

The registry keeps enable/disable state in the app data dir. v0.x executes
nothing but those external executables; script plugins are a later,
permission-gated milestone. `docs/plugin-development.md` is the authoring
guide (plan) — `crates/plugins` is the (future) implementation.

## Testing strategy

- **Unit** — every `core` type and the i18n layer (key parity between
  locales, placeholder-free static keys, enum↔key mapping).
- **Integration** — `services` exercises real processes (`sleep`/`perl`
  guards with skip-if-absent); `cli` drives the compiled binary end-to-end
  against a generated stack file.
- **Platform** — `cargo check` cross-target runs for
  `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` locally; full CI build
  matrix on windows/macos/linux for everything (the M0 authoring sandbox has
  no webkit2gtk, so `crates/app` compiles only in CI — documented in the
  roadmap M0 notes).
- **CI guards** — audit-trail check, i18n check (no raw UI strings, key
  parity), tech-debt reference check (`unimplemented!("tech_debt #n")` ids
  must exist in the ledger).

## Milestone discipline

Milestone scope is frozen before work starts (`docs/execution-guide.md`):
the session log records what was done, what failed, what was deferred — and
anything deferred lands in `docs/tech_debt.md` with a number the code
references.
