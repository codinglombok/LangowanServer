# Architecture

This document describes the crate layout, the data flow between them, and
the design of the core mechanisms — service control, the runtime install
pipeline and the plugin system — as of M1. It links every non-obvious choice
to an ADR or a row in `docs/decision.md`. Sections about milestones M2+
describe the plan, not shipped features.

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

| Crate | M0/M1 state | Role |
| --- | --- | --- |
| `core` | **implemented + tested (43 tests)** | Domain: `Stack`, `Service`, `ServiceState`, `ServiceKind`, `PortSpec`, `Project`, version-catalog manifests (`catalog`: per-target packages with `variant`/`mirrors`/`package_kind`), stack presets (`preset`), stack-file load/save (transactional, timestamped backup), Fluent i18n. |
| `services` | **implemented + tested (18 tests)** | `ServiceController` trait; `PlainProcessController` (detached spawn with stdout/stderr captured to `<run_dir>/<svc>.log`, pid files, graceful stop with timeout, force kill); `port_in_use`; `logtail` (follow + rotate-aware log tailing). Windows/Linux paths both compile (cross-checked). |
| `cli` | **implemented + tested (8 integration tests)** | `status`, `start`, `stop`, `logs <svc> [--follow]`, `install <runtime> --version …`, `presets`; binaries `langowanserver` and `lsrv`. |
| `downloader` | **implemented + tested (23 tests)** | M1: manifest registry (honest unsupported-runtime error), resumable size-capped fetch, SHA-256 verify **before** extract, zip-slip-safe extraction (zip/tar.gz/tar.xz), atomic install with `provenance.json`, mirror failover, progress events. |
| `app` | **implemented; compiled in CI** | Tauri v2 shell: dashboard v0, tray, locale switcher, About page; UI in `crates/app/ui` (no build step). The Install tab stays disabled until the GUI wiring lands (tech_debt #20). |
| `config` | skeleton (`unimplemented!("tech_debt #11")`) | M2: transactional editors for httpd/nginx/php/mysql configs. |
| `plugins` | skeleton (`unimplemented!("tech_debt #12")`) | M5: declarative plugin registry (ADR-0005). |
| `projects` | skeleton (`unimplemented!("tech_debt #13")`) | M5: template scaffolding. |
| `aichat` | skeleton (`unimplemented!("tech_debt #14")`) | M9: optional AI assistant backend. |

## Runtime install pipeline (M1, `crates/downloader`)

The M1 milestone turned the downloader skeleton into the real pipeline. The
data flow for `langowanserver install mysql --version 8.4.9`:

```text
CLI / GUI
   │  runtime id, version, variant, install root
   ▼
ManifestRegistry::load_dir(manifests/)          ← every *.toml parsed + validated;
   │  RuntimeManifest                              unknown id ⇒ error listing
   │                                               all supported runtimes
   ▼
install_package(manifest, version, variant, target, layout, opts, progress)
   │
   ├─ 1. resolve   RuntimeVersion + PlatformPackage for (target, variant);
   │               missing ⇒ error naming available versions/variants/targets
   ├─ 2. download  reqwest (rustls) + tokio, redirect-limited, hard size cap;
   │               .part file in a deterministic workspace
   │               <root>/.tmp-<runtime>-<version>[-<variant>]/ ⇒ interrupted
   │               downloads RESUME via `Range: bytes=N-`; a server without
   │               range support restarts from zero (both are safe: only the
   │               checksum decides). Mirrors tried in order on network
   │               errors only — a checksum mismatch aborts (D-014).
   ├─ 3. verify    SHA-256 streamed while downloading AND re-read from disk
   │               BEFORE extraction; mismatch ⇒ nothing installed
   ├─ 4. extract   zip / tar.gz / tar.xz with zip-slip protection
   │               (component-wise path vetting; symlinks/hardlinks rejected;
   │               tar-bz2 ⇒ explicit UnsupportedArchive — tech_debt #18);
   │               runs in spawn_blocking off the async runtime
   ├─ 5. install   provenance.json (url, sha256, target, date, app version)
   │               written into the extracted tree, then ONE rename
   │               <root>/<runtime>/<version>[-<variant>]/ — atomic, never
   │               overwriting an existing install (AlreadyInstalled)
   └─ ▶ progress events for every phase (Phase::Resolving…Done) — the CLI
          prints progress lines; the GUI will forward them to the webview
          (tech_debt #20)
```

Layout: `<root>/<runtime>/<version>[-<variant>]/` holds each install;
`<root>/.tmp-<runtime>-<version>[-<variant>]/` is the (deterministic, hence
resume-capable) workspace and is wiped after success or after a
verification failure. Service logging feeds the reader side: children write
`<run_dir>/<svc>.log` (D-017) and `services::logtail` tails those files
with rotation detection (Unix inode change, size shrink) for
`langowanserver logs <svc>`.

Stack presets (`stacks/*.toml`, `core::preset`) are the data recipes that
combine installed runtimes into a named stack (LAMP, LEMP, …); turning a
preset into a real `langowanserver.toml` is planned work built on top of
this pipeline.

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
  against a generated stack file; `downloader` runs the full
  download→verify→extract→install pipeline against in-process HTTP file
  servers (valid / corrupted / truncated checksums, resume-after-interrupt
  with a real `Range` request, mirror failover, zip-slip rejection with the
  committed malicious archives in `testdata/`), plus a test that loads and
  validates every committed manifest and preset.
- **Platform** — `cargo check` cross-target runs for
  `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` locally; full CI build
  matrix on windows/macos/linux for everything (the M1 authoring sandbox has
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
