# Repository structure

Annotated tree of the M0 repository, plus the "where do I add X" navigation
table. The tree below mirrors the actual files on disk (M0); items marked
(planned) are reserved by this layout and documented by the linked doc.

```text
langowanserver/
├── Cargo.toml               # workspace: 9 crates, shared dep versions
├── Cargo.lock               # committed (workspace has binaries)
├── .gitignore
├── README.md                # English, badges, quickstart
├── LICENSE                  # dual-license explainer
├── LICENSE-MIT              # MIT full text
├── LICENSE-APACHE           # Apache-2.0 full text
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
├── about/                   # bundled, owner-editable About content
│   ├── about.md             # shipped as the About page (app + docs)
│   ├── license.md           # license summary shown in-app
│   └── donate.md            # donation text (defaults have no real links)
├── docs/
│   ├── masterplan.md        # vision, users, comparison, non-goals
│   ├── architecture.md      # crates, data flow, service/plugin design
│   ├── design.md            # UX: dashboard, panels, wireframes-as-text
│   ├── decision.md          # decision log (index rows → ADRs)
│   ├── library-analysis.md  # every significant crate: role/version/license
│   ├── repository-structure.md  # this file
│   ├── plugin-development.md    # plugin authoring guide (PLAN for M5)
│   ├── build-from-source.md     # per-OS compile guide
│   ├── execution-guide.md       # session/milestone/audit-trail rules
│   ├── ai-providers.md          # AI panel setup guide (PLAN for M9)
│   ├── tech_debt.md             # debt ledger (code references #ids)
│   ├── changelog.md             # Keep a Changelog + SemVer
│   ├── roadmap.md               # M0..M9 + acceptance criteria
│   ├── i18n.md                  # translator guide
│   └── adr/
│       ├── ADR-0001-gui-framework.md
│       ├── ADR-0002-download-runtimes-not-vendored.md
│       ├── ADR-0003-license.md
│       ├── ADR-0004-i18n-fluent.md
│       └── ADR-0005-declarative-first-plugins.md
├── crates/
│   ├── core/                # domain: Stack, Service, ServiceState, PortSpec,
│   │                        #   Project, version catalog, i18n (fluent)
│   ├── services/            # ServiceController trait + plain-process impl
│   ├── cli/                 # binaries langowanserver + lsrv
│   ├── app/                 # Tauri v2 desktop shell
│   │   ├── tauri.conf.json
│   │   ├── icons/           # generated icons (PNG + ICO)
│   │   ├── ui/              # static frontend (index.html/main.js/styles.css)
│   │   └── src/             # main.rs, commands.rs, tray.rs, persist.rs
│   ├── config/              # (planned M1) transactional config editors
│   ├── downloader/          # (planned M2) fetch + verify + extract
│   ├── plugins/             # (planned M5) plugin registry
│   ├── projects/            # (planned M5) templates/scaffolding
│   └── aichat/              # (planned M9) AI assistant backend
├── manifests/               # runtime manifests (planned M1/M2, README now)
├── plugins/                 # bundled declarative plugins (planned M5, README now)
├── examples/
│   ├── dev-stack.toml       # safe Unix demo stack (sleep)
│   └── dev-stack.windows.toml
├── locales/
│   ├── en.ftl               # default locale
│   └── id.ftl               # Bahasa Indonesia
├── logs/
│   ├── index.md             # one row per session (append-only)
│   └── 2026_11_27-…_langowanserver_sesi-M0_generate.log.md
└── .github/
    ├── workflows/
    │   ├── ci.yml           # fmt+clippy+test+build matrix + guards
    │   ├── artifacts.yml    # workflow_dispatch binary packages
    │   ├── release.yml      # tag v* → draft release + SHA256SUMS
    │   └── publish.yml      # crates.io publish (gated, M2+)
    ├── ISSUE_TEMPLATE/
    │   ├── bug_report.md
    │   ├── feature_request.md
    │   ├── plugin_proposal.md
    │   └── config.yml
    ├── PULL_REQUEST_TEMPLATE/
    │   ├── pull_request_template.md
    │   └── plugin_manifest.md
    └── scripts/
        ├── check_audit_trail.sh
        ├── check_i18n.sh
        └── check_tech_debt_refs.sh
```

## Where do I add X?

| I want to… | Go to | Notes |
| --- | --- | --- |
| Add a service to my local stack | your `langowanserver.toml` (copy `examples/dev-stack.toml`) | `start` is an argv vector, never a shell line |
| Add a runtime version (e.g. MySQL 8.4) | `manifests/mysql.toml` (planned M1/M2) | data only: URLs + SHA-256 per platform, validated in CI |
| Add an external tool plugin (e.g. HeidiSQL) | `plugins/tools/<id>.toml` (planned M5) + `docs/plugin-development.md` | launch args + per-OS availability; no code |
| Add a project template | `plugins/templates/<id>.toml` (planned M5) | file-tree manifest, optional checksummed archive |
| Add a UI string | `locales/en.ftl` **and every other locale file** + `crates/core/src/i18n.rs` (`ALL_KEYS`/`STATIC_KEYS`) | CI fails on key parity drift; never hardcode strings in `crates/app/ui` |
| Add a language | `locales/<lang>.ftl` + `SUPPORTED_LOCALES` in `crates/core/src/i18n.rs` + guide in `docs/i18n.md` | key-parity test + i18n CI check must pass |
| Add a CLI subcommand | `crates/cli/src/lib.rs` | M0 scope is fixed (status/start/stop); new commands belong to their milestone |
| Add a Tauri command | `crates/app/src/commands.rs` | wrap blocking work in `tauri::async_runtime::spawn_blocking`; translate user-facing errors |
| Fix a service-control bug | `crates/services/` | trait first (`ServiceController`), keep platform code in `platform_unix.rs` / `platform_windows.rs` |
| Record a decision | `docs/decision.md` (row) + `docs/adr/ADR-0NNN-*.md` | ADRs are immutable once accepted; supersede instead of editing |
| Report planned-but-missing work | `docs/tech_debt.md` | new numbered entry; reference from code via `unimplemented!("tech_debt #n")` |
| Log a work session | `logs/<timestamp>_…_sesi-M<N>_generate.log.md` + `logs/index.md` row | rules in `docs/execution-guide.md`; CI enforces |
| Change milestones | `docs/roadmap.md` | milestones are commitments; changes need a decision row |
