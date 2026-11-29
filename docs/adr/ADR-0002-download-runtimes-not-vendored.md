# ADR-0002: Download runtimes at runtime — never vendor server binaries

- Status: accepted
- Date: 2026-11-27
- Deciders: project maintainers (M0 session)
- Related: D-002 in `docs/decision.md`, `crates/core::catalog`, `crates/downloader` (M2), `manifests/` (M1)

## Context

LangowanServer's purpose is to install and control Apache, Nginx, MySQL,
MariaDB, PostgreSQL, MongoDB, PHP and friends. Two possible delivery models
exist:

1. **Vendor the binaries** (what XAMPP/WAMP effectively do): ship compiled
   distributions inside the app/repo.
2. **Download official distributions at runtime**, verify them, install into
   a user-owned data directory.

The project charter forbids binaries of these runtimes in the repository and
demands SHA-256 verification of everything downloaded.

## Decision

Model 2, with these normative rules:

1. **Nothing server-ish is committed to this repo** — no archives, no
   binaries, no "cached" copies. The repo ships *manifests*: TOML files
   under `manifests/` (one per runtime, one entry per version per platform)
   containing only metadata: official URL, SHA-256, archive kind, layout
   (`strip_components`, binary paths). Types: `crates/core::catalog`.
2. **Every download is verified before extraction.** The M2 downloader
   computes SHA-256 while streaming and compares against the manifest
   *before* any file is placed. A mismatch is an explicit, user-visible
   error — never a warning, never a "continue anyway".
3. **Official sources only.** URLs point at upstream project distributions
   (dev.mysql.com, nginx.org, windows.php.net, …). Mirrors may be added per
   manifest with their own checksums; a mirror without a checksum entry is
   invalid by schema.
4. **User-owned data dir.** Runtimes install under the app data directory
   (per-version side-by-side: `<runtime>/<version>/`), removable via the
   install panel. The app never writes outside its data dir + the stack
   dir's run state.
5. **Licensing stays with upstream.** We redistribute nothing; the About
   page states each runtime keeps its own license.

## Reasons

- **Trust chain:** shipping binaries means every packager and mirror can
  tamper with them; checksum-verified downloads from official sources keep
  the trust chain anchored upstream.
- **Size & repo health:** server runtimes are hundreds of MB; a repo that
  vendors them is uncloneable and unreviewable.
- **Licensing:** redistributing MySQL/PHP/… builds drags their licenses
  (and trademark rules) into ours; downloading from upstream keeps each
  license with its vendor.
- **Versioning:** side-by-side versions and per-project pinning are
  natural when each version is just one more manifest entry.

## Consequences

- First-run experience requires network access (documented; offline
  installation can be added later as a signed-bundle feature — a new ADR).
- The M2 downloader carries real security weight: redirect handling, size
  caps, checksum-before-extract, no execution of downloaded content except
  the declared binaries of the runtime itself.
- Manifest drift is a risk: a wrong SHA-256 bricks an install. CI validates
  manifest shape; a periodic "checksum freshness" job is planned with the
  M2/M3 work.
