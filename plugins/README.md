# Declarative plugins

Bundled **declarative** plugins live here once the plugin system ships:

- `tools/*.toml` — launch-only integrations with external applications
  (HeidiSQL, Notepad++, VS Code, Git CLI, GitHub Desktop, per-OS terminal
  with the stack PATH injected, …).
- `templates/*.toml` — project scaffolds (PHP native, WordPress, Laravel).

**Status (M0): planned.** The schema, security model and authoring guide are
already normative:

- `docs/plugin-development.md` — manifest schema v1 and lifecycle (PLAN for
  M5, when `crates/plugins` stops returning `unimplemented!("tech_debt #12")`)
- `docs/adr/ADR-0005-declarative-first-plugins.md` — no third-party code
  execution in 0.x; manifests are closed schemas; downloads are inert

Rule of thumb for reviewers: a plugin PR is a diff of **data**. If a
manifest needs code to work, the design is wrong — bring it back to the
schema or propose a schema extension through an ADR.
