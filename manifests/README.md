# Runtime manifests

This directory holds the **data-driven runtime manifests** (one TOML file
per runtime: apache, nginx, mysql, mariadb, postgresql, mongodb, php,
sqlite) that tell LangowanServer which official distributions to download,
verify (SHA-256) and install — see ADR-0002 and the types in
`crates/core::catalog`.

**Status (M1): shipped.** Every runtime above has a manifest with pinned
versions and SHA-256 checksums. `ManifestRegistry::load_dir` (in
`langowanserver-downloader`) parses and validates all of them; CI covers
this via `crates/downloader/tests/install.rs::real_manifests_and_presets_validate`.
No binaries ever live here — only URLs, checksums and layout metadata.

## Schema (v1)

```toml
id = "mysql"                    # slug, matches the file name
display_name = "MySQL"
category = "database"           # web-server | database | php-runtime | quick-app | tool
homepage = "https://dev.mysql.com/"

[[versions]]
version = "8.4.9"

[[versions.packages]]           # one block per (target, variant)
target = "linux-x64"            # windows-x64 | windows-x86 | windows-arm64
                                # | mac-os-universal | mac-os-x64 | mac-os-arm64
                                # | linux-x64 | linux-arm64
variant = "cli-tools"           # optional label distinguishing packages of the
                                # same runtime+version+target (php: nts/ts;
                                # sqlite: cli-tools/embedded). Omit when the
                                # target has a single package.
url = "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.9-….tar.xz"
mirrors = []                    # optional official mirrors, tried in order on
                                # network failures; a checksum mismatch on any
                                # source is a hard failure (no failover)
sha256 = "…"                    # 64 hex chars — verified BEFORE extraction
archive = "tar-xz"              # tar-gz | tar-xz | zip (tar-bz2 is an
                                # explicit "not supported yet" — tech_debt #18)
strip_components = 1
binaries = ["bin/mysqld"]       # executables inside the archive; required for
                                # binary packages, optional for source ones
package_kind = "binary"         # binary (default) | source
```

## Validation rules (enforced by `core::catalog` and `ManifestRegistry`)

- https-only URLs — with one narrow exception: loopback
  `http://127.0.0.1[:port]`/`http://localhost[:port]` URLs are allowed so
  the downloader can be integration-tested against an in-process server.
  Any remote plain-http URL is rejected.
- well-formed SHA-256, no duplicate versions, at least one package per
  version, at least one binary per *binary* package, variant labels must be
  valid ids, mirrors must also satisfy the URL rule.

## Checksum provenance (M1 honesty rules)

Every `sha256` in these manifests names, in a comment, the official source
it came from. Two cases exist:

1. **Official publication exists** — the value is copied verbatim from the
   upstream sidecar file / official JSON feed
   (apache: `downloads.apache.org/httpd/*.sha256`; postgresql:
   `ftp.postgresql.org/pub/source/v*/…sha256`; mongodb:
   `downloads.mongodb.org/current.json`; php source: the php.net
   `releases` JSON API).
2. **No official publication exists** — the value was computed directly from
   the official download at the cited URL, on the date in the comment
   (nginx: upstream publishes PGP only; mysql/mariadb: checksums are shown
   only inside the JS download UI, no sidecar files; php Windows builds and
   sqlite: no sidecar files). The cited URL is the source of truth; nothing
   is ever guessed.

Manifest PRs are reviewed like security patches (`CONTRIBUTING.md`): a
changed checksum without a provenance comment is rejected in review.

## Known per-target gaps (deliberate, not oversights)

- MySQL: no windows-x64 zip is published upstream for 8.4.9 (HTTP 404) —
  nothing pinned rather than a guessed URL.
- PostgreSQL: official-sources-only rule ⇒ official *source* tarballs only;
  the Windows/macOS installers upstream links are third-party (EDB) and are
  deliberately not pinned.
- Linux apache/nginx/php/postgresql packages are *source* distributions
  (`package_kind = "source"`): they download, verify and extract fine, but
  running them needs a build step — planned work (docs/tech_debt.md #19).

The installer reports "no package for target" for any gap instead of
falling back silently.
