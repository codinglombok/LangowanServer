# UI/UX design

This document defines the user-facing design: the dashboard-first main
window, the config panel, the plugin gallery, the About/donation pages, and
the honesty rules every screen follows. M0 ships the dashboard shell, the
tray and the About page; the config panel, install panel and plugin gallery
are **visibly disabled tabs** — planned work, not hidden work.

## Design principles

1. **Dashboard first.** The main window *is* the dashboard: the user opens
   the app to see what is running and drive it. Navigation never buries
   service state behind a menu.
2. **Honest controls.** A button either works or is visibly disabled with a
   tooltip pointing to `docs/tech_debt.md`. No fake buttons, no dead ends
   that pretend to work, no hidden features.
3. **State is observable.** Every service card shows state, pid (when
   running), and per-port occupancy. A crashed service says `crashed`, not
   `stopped`.
4. **Localized from the first pixel.** All strings come from
   `locales/*.ftl`; the language switcher works end-to-end (en, id in M0;
   twelve seed locales by M8). Technical data (service names, paths, ports)
   is user data and is not translated.
5. **Keyboard/screen-reader sane.** Real buttons, `aria-disabled` on
   disabled tabs, `role="status"` on the message line, focusable tabs.

## Main window (dashboard v0 — shipped)

```text
┌──────────────────────────────────────────────────────────────────────┐
│ ▉ LangowanServer    [Dashboard] [Config (planned)] [Install (planned)]│
│                     [Plugins (planned)] [About]    Language [en ▾]   │
├──────────────────────────────────────────────────────────────────────┤
│ Stack: dev     /home/user/project/langowanserver.toml                │
│                                                                      │
│ Services                                                             │
│ ┌───────────────────────────┐  ┌───────────────────────────┐         │
│ │ Apache HTTP    Web server │  │ MySQL 8.4      Database   │         │
│ │ State   [running]         │  │ State   [crashed]         │         │
│ │ PID     4242              │  │ Ports  3306/TCP — in use  │         │
│ │ Ports  80/TCP — in use,   │  │ [Start] [Stop] [Restart]  │         │
│ │        443/TCP — in use   │  │  (Stop→"not running",     │         │
│ │ [Start*] [Stop] [Restart] │  │   explicit, no silence)   │         │
│ └───────────────────────────┘  └───────────────────────────┘         │
│                                                                      │
│ LangowanServer 0.1.0                                                 │
└──────────────────────────────────────────────────────────────────────┘
* Start is disabled while a service is running; Stop/Restart while stopped.
  Services without a process definition (or disabled in the stack file) keep
  all three buttons disabled with the card-no-control-hint tooltip.
```

Behavior:

- Cards re-render on every action and on a 10 s interval poll; state comes
  from the service controller, so externally-started processes still show
  `running` and externally-killed ones `crashed`.
- Action results and errors appear in a status line (`role="status"`,
  `aria-live="polite"`) and are translated (`msg-started`, `msg-stopped`,
  `msg-already-running`, ...). Unknown backend errors are shown verbatim in
  the status line — never silently swallowed.
- Disabled tabs carry the tooltip "This section is planned but not
  implemented yet — see docs/tech_debt.md in the repository." and a
  `(planned)` suffix chip. Hovering is enough; clicking does nothing
  (`disabled` + `aria-disabled`).
- A missing stack file renders the empty state with instructions (create
  `langowanserver.toml`, see `examples/`, or set `LANGOWANSERVER_STACK`);
  an unparseable one renders a translated error banner with the parser
  reason.

## System tray (shipped)

- Tray icon = app icon; left-click raises/focuses the dashboard.
- Right-click menu: **Show LangowanServer** / **Quit** — both localized.
- M0 limitation (tech_debt #5): labels resolve at startup; switching
  language re-renders the window immediately but the tray after restart.
  Tray service quick-actions are planned with the M3 tray rework.

## About page (shipped)

Static content, no backend beyond reading three bundled files:
`about/about.md` (project story), `about/license.md` (license summary),
`about/donate.md` (support text). Owners can override these by replacing the
files in the app data directory (override loader planned with the settings
work; M0 ships the bundled defaults). Content renders as monospace-prefixed
text blocks — markdown sources shown honestly, no HTML sanitization risk.

## Config panel (planned, M6 — currently a disabled tab)

```text
┌ Config ─────────────────────────────────────────────────────────┐
│ [php.ini ▾ (PHP 8.3.14)]   [extension toggles: ✓curl ✓mbstring] │
│ ┌────────────────────────────────────────────────────────────┐  │
│ │ memory_limit = 512M          [validated: ok]               │  │
│ │ post_max_size = 64M          [error: max_upload > memory]  │  │
│ └────────────────────────────────────────────────────────────┘  │
│ [Save (transactional, backup: php.ini.bak-1774...)] [Revert]    │
└─────────────────────────────────────────────────────────────────┘
```

Design contract: every edit is validated client-side *and* server-side
(`crates/config::validate_ini_edit`), applied transactionally with a
timestamped backup, and reversible from the panel. The panel also hosts the
stack-file editor (tech_debt #15).

## Install panel (planned, M2 — currently a disabled tab)

Manifest-driven list grouped by category (web server / database / PHP
runtime / quick app): each row shows available versions, installed versions,
per-platform package status, and SHA-256 verification state. Install =
download → verify → extract → register; no unsigned/unverified binary is
ever registered (ADR-0002). Progress is cancellable; failures name the
checksum mismatch explicitly.

## Plugin gallery (planned, M5 — currently a disabled tab)

Two sections: **Tools** (launch-only, external executables with per-OS
availability) and **Templates** (project scaffolding). Each card shows the
manifest's declared data — nothing executes on click except the declared
external launch, and every manifest links to its source file for review
(ADR-0005).

## About/donation pages

Covered above (shipped static pages). The donation page intentionally ships
with placeholder funding channels and says so (owner-editable file).

## Wireframe rule for future milestones

Any new screen lands in this document as an ASCII wireframe + behavior list
*before* the milestone implementing it starts — matching the docs-first rule
of the repository.
