# Runtime manifests

This directory holds the **data-driven runtime manifests** (one TOML file
per runtime: apache, nginx, mysql, mariadb, postgresql, mongodb, php,
sqlite) that tell LangowanServer which official distributions to download,
verify (SHA-256) and install — see ADR-0002 and the types in
`crates/core::catalog`.

**Status (M0): planned.** The manifest files themselves land with milestone
M1 (format + validation) and M2 (downloader consumes them); this directory
ships the contract documentation first so manifest PRs can be reviewed
against a fixed schema. No binaries ever live here — only URLs, checksums
and layout metadata.

## Planned schema (v1)

```toml
id = "mysql"                    # slug, matches the file name
display_name = "MySQL"
category = "database"           # web-server | database | php-runtime | quick-app | tool
homepage = "https://dev.mysql.com/"

[[versions]]
version = "8.4.3"

[[versions.packages]]           # one block per target platform
target = "linux-x64"            # windows-x64 | windows-arm64 | mac-os-universal
                                # | mac-os-x64 | mac-os-arm64 | linux-x64 | linux-arm64
url = "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.3-….tar.xz"
sha256 = "…"                    # 64 hex chars — verified BEFORE extraction
archive = "tar-xz"              # tar-gz | tar-xz | tar-bz2 | zip
strip_components = 1
binaries = ["bin/mysqld", "bin/mysql"]
```

Validation rules (enforced in CI once manifests exist): https-only URLs,
well-formed SHA-256, no duplicate versions, at least one package per
version, at least one binary per package. The example above is
illustrative — real manifests must carry checksums fetched from/confirmed
against official sources, noted per entry.
