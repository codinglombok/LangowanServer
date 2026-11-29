//! Optional AI assistant panel (M9): provider-agnostic chat backend.
//!
//! **Skeleton crate — planned for milestone M9.** The AI panel is optional,
//! off by default, and configured by the user following
//! `docs/ai-providers.md` (provider name, API base URL, model, key).
//! Suggestions flow one way: chat -> manifest draft -> user review — the
//! assistant never writes manifests directly.
//!
//! It exists in the M0 workspace so module boundaries are real and CI
//! compiles it everywhere; it ships no behavior yet. Every planned entry
//! point returns an explicit `unimplemented!` marker tied to a ledger entry
//! in `docs/tech_debt.md`.

/// Send `prompt` to the configured provider and return the assistant reply.
///
/// `unimplemented!("tech_debt #14")` — milestone M9 work; see
/// `docs/tech_debt.md` entry #14 and `docs/ai-providers.md`.
pub fn chat(_provider_config: &str, _prompt: &str) -> String {
    unimplemented!("tech_debt #14")
}
