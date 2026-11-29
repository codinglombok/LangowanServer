# License summary

Copyright © 2026 codinglombok. LangowanServer is dual-licensed under your
choice of:

- the **MIT License**, or
- the **Apache License, Version 2.0**.

Full texts ship with every copy of the project and live at the repository
root: `LICENSE-MIT` and `LICENSE-APACHE` (the top-level `LICENSE` file
explains the choice). Unless you state otherwise, any contribution submitted
for inclusion is dual-licensed under both, without additional terms or
conditions.

## Why dual licensing

This matches the dominant convention of the Rust ecosystem (`rust`, `tokio`,
`serde` and most of the crates we depend on are `MIT OR Apache-2.0`), which
keeps compatibility checks trivial for distributors:

- **MIT** is the shortest path for embedders and packagers: permissive,
  familiar, one page.
- **Apache-2.0** adds an explicit patent grant and trademark protection,
  which matters for a tool that orchestrates third-party server software.

Users and downstream distributors may choose either license for their copy;
they do not need to comply with both.

## Third-party components

Dependencies keep their own licenses. A per-crate list — name, version,
license, and why it was chosen — is maintained in
`docs/library-analysis.md` and regenerated from the lockfile as the
dependency set grows.

## Note on downloaded runtimes

The Apache, Nginx, MySQL, MariaDB, PostgreSQL, MongoDB and PHP distributions
LangowanServer downloads are governed by their own licenses, fetched from
official sources and checksum-verified. LangowanServer never repackages or
redistributes them; the app is a downloader and controller, not a
distribution channel.
