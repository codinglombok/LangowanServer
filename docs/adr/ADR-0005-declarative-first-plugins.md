# ADR-0005: Declarative-first plugins — no third-party code execution in 0.x

- Status: accepted
- Date: 2026-11-27
- Deciders: project maintainers (M0 session)
- Related: D-005 in `docs/decision.md`, `docs/plugin-development.md`, `crates/plugins` (M5)

## Context

The charter requires a plugin ecosystem (tools like HeidiSQL/VS Code,
project templates like WordPress/Laravel, built-in MD editor + PDF viewer)
while the product is a local tool that runs on developer machines with
broad file access. The classical plugin model — arbitrary code loaded and
executed — is the single largest security risk such a tool can take on.
The charter fixes the direction: declarative-first, and v0.x **never
executes arbitrary third-party code**.

## Decision

1. **A plugin is data.** One TOML manifest per plugin (schema in
   `docs/plugin-development.md`): identity, i18n keys, per-OS availability,
   optional download (URL + SHA-256 through the ADR-0002 pipeline), and —
   for tools — launch-only entries pointing at executables already
   installed on the user's machine.
2. **Manifests are closed schemas.** Unknown fields are hard errors in CI
   and at load time. In particular there is no `script`, `command`, `hook`
   or `binary` field a manifest could smuggle code through. This is the
   load-bearing rule: schema closure is the security boundary.
3. **Downloads are inert.** If a manifest ships content (templates,
   quick-app bundles), that content is checksum-verified and *extracted as
   files*, never executed. Executing a downloaded file is never a plugin
   action.
4. **Tool launch is the only dynamic act:** resolve the declared executable
   → spawn detached with declared args (single substitution token:
   `{project_dir}`) → optionally inherit a PATH augmented with the stack's
   tool dirs (Laragon-style). LangowanServer never inspects, patches,
   updates or supervises the tool.
5. **Script plugins are a future milestone** (not 0.x), requiring:
   - an explicit permission model (capabilities: filesystem scope, network,
     process spawn) shown to and approved by the user per plugin;
   - manifests that declare the permissions they need, with a review
     surface in the UI;
   - a sandboxed runner (separate process, minimal handles) — design ADR
     to be written before any implementation.
   Nothing silent, ever: no "run to find out", no auto-enable.

## Reasons

- **Attack surface:** a local dev panel with project/file access is a
  juicy supply-chain target; declarative manifests are auditable text —
  a maintainer review of a manifest *is* the security review.
- **Reviewability:** PRs adding plugins are diffs of TOML, not diffs of
  code; CI can validate them mechanically (https-only, checksum shape,
  i18n parity, closed schema).
- **User trust:** "plugins can only launch programs you already have, and
  download files whose checksums are published" is a promise we can keep.

## Consequences

- Some integrations are impossible until script plugins arrive (deep
  IDE integrations, file watchers) — accepted cost; the built-in MD editor
  and PDF viewer ship as *bundled* features instead of plugins.
- Every new plugin feature request gets checked against rule 2 first;
  extensions to the schema are ADR-level decisions, not patch releases.
- The M5 implementation must keep schema closure at runtime (deny unknown
  fields in serde with `deny_unknown_fields`), not just in CI.
