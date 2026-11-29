# ADR-0003: License — dual MIT OR Apache-2.0

- Status: accepted
- Date: 2026-11-27
- Deciders: project maintainers (M0 session)
- Related: D-003 in `docs/decision.md`, `LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`

## Context

The charter fixes the choice to "MIT or Apache-2.0 — decide". The project
is a Rust workspace intended for crates.io publication of its library
crates, heavy on permissively-licensed dependencies, and meant to be forked
by self-hosters.

## Decision

**Dual license: `MIT OR Apache-2.0`** (SPDX expression), the ecosystem
standard for Rust. Implementation in the repo:

- `LICENSE` — a short explainer naming the expression and what it means.
- `LICENSE-MIT`, `LICENSE-APACHE` — full canonical texts.
- Every crate manifest carries `license.workspace = true` →
  `MIT OR Apache-2.0`.
- `about/license.md` (shipped in-app) summarizes the choice for users.
- Contributions are accepted under the same dual license by default
  (stated in `CONTRIBUTING.md` and the license summary page).

## Reasons

- **Ecosystem compatibility:** `rust`, `tokio`, `serde`, `clap`, `tauri`,
  and every M0 dependency we use are MIT and/or Apache-2.0 (see
  `docs/library-analysis.md` for the fetched license strings). Dual-licensing
  ourselves the same way keeps distribution/packaging checks trivial.
- **MIT** — maximum familiarity and simplicity for embedders and distro
  packagers; one page, no conditions beyond attribution.
- **Apache-2.0** — explicit patent grant and defensive-termination clauses,
  which matter for a tool orchestrating third-party server software; also
  an explicit trademark clause.
- **User freedom:** "OR" means downstream picks one; nobody complies with
  both.

## Consequences

- crates.io metadata can express the dual license directly.
- Any future *single*-license change would require consent tracking from
  all contributors — effectively a rewrite of history; therefore this ADR
  is meant to be stable. Superseding it would need a new ADR plus a
  re-licensing effort we do not plan.
- Code copied into the project (snippets, scripts) must be compatible with
  at least one of the two licenses; COPYING-style attribution belongs in
  the source header of the copied file.
