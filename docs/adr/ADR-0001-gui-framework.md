# ADR-0001: Desktop GUI framework — Tauri v2

- Status: accepted
- Date: 2026-11-27
- Deciders: project maintainers (M0 session)
- Related: D-001 in `docs/decision.md`, `docs/design.md`

## Context

LangowanServer needs a desktop GUI on Windows 10+, macOS 13+ and Linux
(x64 + aarch64): a dashboard-first main window, config panel, plugin
gallery, install panel, About/donation pages, a later optional AI panel, and
a system tray. Constraints from the project charter: **100% Rust — no C++,
no Electron**, small deliverables, and a team of contributors who should be
able to touch the UI without learning a heavyweight build system.

## Options considered

| Option | Strengths | Weaknesses (for us) |
| --- | --- | --- |
| **Tauri v2** | Rust core; uses the OS webview (no bundled Chromium → small binaries); first-class tray + menu + updater + bundler for NSIS/MSI/DMG/deb/rpm/AppImage; stable v2 API set with documented MSRV; frontend can be a plain static directory — no Node build step | UI layer is web tech (mitigated: we treat it as a thin view over Rust commands; all logic stays in Rust crates) |
| `egui` | Pure Rust immediate-mode; single binary; no system deps beyond winit | Tray/menu/updater/packaging all hand-rolled; immediate-mode redraw model fits dashboards poorly on battery; text/RTL pipeline weaker for the 12-locale goal |
| `iced` | Elm-style pure Rust; clean state model | Younger ecosystem; no built-in tray; packaging story immature; accessibility still maturing |
| Electron | Huge ecosystem | Violates the charter (no Electron, no Node runtime, ~150 MB+ binaries) |

## Decision

**Tauri v2**, with a deliberately minimal usage surface:

- The frontend is a **static directory** (`crates/app/ui`): plain HTML/CSS/
  JS, no bundler, no npm — reviewed like source, shipped as assets.
- The webview only renders and dispatches; **all logic lives in Rust
  crates** behind six typed commands (dashboard_state, service_action,
  locale handling, about content).
- Tray icon feature enabled; CSP locked to `default-src 'self'` (no inline
  scripts/styles).
- All Tauri APIs used in M0 were verified against docs.rs 2.12.7 signatures.

## Consequences

- Positive: smallest plausible binaries; official packaging path for M7;
  tray/menu/updater solved by the framework; UI contributors edit
  static files; CI needs only Rust + per-OS webview dev packages.
- Negative: Linux builds depend on webkit2gtk-4.1 dev libraries (documented
  in `docs/build-from-source.md`; headless environments — like the M0
  authoring sandbox — can't compile `crates/app` locally, which we state
  honestly in logs); UI is web tech, so we accept a second rendering
  language inside an otherwise-Rust repo.
- Revisit trigger: if Tauri's Linux dependency burden ever blocks a
  promised target (e.g. aarch64 distros without webkit2gtk-4.1), re-evaluate
  — decision would be superseded in a new ADR, not edited here.
