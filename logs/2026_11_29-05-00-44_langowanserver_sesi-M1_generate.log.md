# LangowanServer — M1 session log

- Timestamp: 2026-11-29 05:00:44 UTC
- Milestone: M1
- Prompt pack: M1-v1 (2026-11-29; session bootstrap prompt "MILESTONE 1 —
  RUNTIME DOWNLOADER + STACK PRESETS")
- Commit before: `55e3fa6` (M0 tip)
- Commit after: `60ba6d7` (feat(M1) milestone commit); log/index committed
  separately as `chore(logs)` on top
- Environment: Linux sandbox (kernel 5.10.134, x86_64), no webkit2gtk
  system libraries (as in M0 → `crates/app` verified by CI only); Rust
  stable installed fresh via rustup at session start (rustc/cargo from the
  stable toolchain, rustfmt + clippy components added); network access
  available and used for the real-artifact checksum research and the
  real-install smoke tests.

## Work done

1. **Bootstrap** — extracted the M0 tarball (git history intact), read
   README/roadmap/decision/tech_debt/changelog/execution-guide, verified
   the baseline (M0 tests green with `cargo test --workspace --exclude
   langowanserver-app`; the app crate needs gdk-3.0 which this sandbox
   lacks — CI compiles it, as documented since M0).
2. **Checksum research against official sources only** (scripts saved
   outside the repo under `/home/z/my-project/scripts/m1_*.sh`; artifacts
   downloaded to `/tmp/m1-artifacts`, never vendored). Findings per runtime:
   - apache 2.4.71 — official `.sha256` sidecar on downloads.apache.org for
     the source tarball; Windows build from Apache Lounge with the sha256
     published in their `.txt` sidecar AND independently computed (match).
   - nginx 1.30.8 (stable) — upstream publishes PGP only ⇒ checksums
     computed from the official downloads (source tar.gz 1,333,387 bytes;
     Windows zip 2,775,867 bytes), URLs cited in the manifest.
   - mysql 8.4.9 — dev.mysql.com exposes sha256 only inside its JS UI and
     the 8.4.9 winx64 zips are 404 upstream ⇒ Linux "minimal" tar.xz
     checksum computed from cdn.mysql.com (76,245,672 bytes); Windows gap
     documented, not guessed.
   - mariadb 11.8.10 (newest 11.8 LTS patch) — no sidecars on
     archive.mariadb.org ⇒ checksums computed from the official bintar
     (413 MB) and winx64 zip (99 MB); layouts verified from the archives.
   - postgresql 18.7 — official `.sha256` sidecar on ftp.postgresql.org;
     official-sources-only rule ⇒ source tarball pinned, EDB installers
     deliberately NOT pinned.
   - mongodb 9.0.8 — official `downloads.mongodb.org/current.json` carries
     sha256 for the community ubuntu2404 tgz and windows zip; Windows zip
     layout verified via a range-request read of the zip central directory.
   - php 8.5.13 (2026-11-19 security release) — source sha256 from the
     official php.net releases JSON; Windows NTS/TS × x64/x86 checksums
     computed (windows.php.net has no .sha256 sidecars — 404 verified;
     the "TS" build is the file WITHOUT the `nts` marker, confirmed by
     downloading: the `-ts-` names are empty/absent).
   - sqlite 3.54.1 — sqlite.org publishes SHA3-256 only ⇒ SHA-256 computed
     from the official tools zips (linux/win/osx-x64/osx-arm64) and the
     amalgamation.
3. **Core schema** — `catalog.rs`: `PlatformPackage` gained `variant`,
   `mirrors`, `package_kind` (source packages may omit `binaries`);
   `TargetOs` gained `WindowsX86` (download-target only, D-016); URL rule
   extended with the documented loopback-http exception for in-process test
   servers; lookup helpers `version_strings`/`package`/`variants_for`.
   New `preset.rs`: `StackPreset` loader + validation (roles, unique
   runtime ids, php_extensions only on php-runtime).
4. **Downloader implemented** (`crates/downloader`, was `unimplemented!(
   "tech_debt #10")`): `ManifestRegistry` (validates every manifest; unknown
   runtime ⇒ error listing all supported ids), resumable size-capped async
   fetch (Range continuation; graceful restart when the server ignores
   Range; mirrors tried on network errors only — checksum mismatch aborts),
   SHA-256 streamed + re-verified from disk before extraction, zip/tar.gz/
   tar.xz extraction with component-wise path vetting (absolute, `..`,
   drive-letter, backslash rejected; symlink/hardlink targets validated to
   stay inside the install root), atomic install into a deterministic
   `.tmp-` workspace + rename, `provenance.json`, progress events for every
   phase, `current_target()` mapping. `tar-bz2` = explicit
   `UnsupportedArchive` (tech_debt #18).
5. **Real-world course correction found by the smoke test** — the first
   real install of MySQL rejected the official archive because it contains
   *internal* symlinks (`lib/libmysqlclient.so`). The blanket "reject all
   links" rule was replaced by "links must resolve inside the install
   directory" (absolute/escaping targets still rejected); unit tests cover
   both cases; the re-run real install then succeeded.
6. **Services** — `PlainProcessController` now appends child stdout/stderr
   to `<run_dir>/<svc>.log` (D-017; spawn fails explicitly if the log file
   cannot be created); new `services::logtail` (blocking, follow +
   rotation-aware via inode change / size shrink, `read_recent`).
7. **CLI** — `logs <svc> [--follow] [--lines N]`, `install <runtime>
   --version <V> [--variant NAME] [--manifests DIR] [--install-root DIR]`
   (progress lines, honesty errors for unknown runtime / missing version /
   unknown variant), `presets [--stacks-dir DIR]`. Stack commands and
   data-driven commands are dispatched separately (install/presets need no
   stack file).
8. **Manifests + presets** — 8 manifests under `manifests/` with provenance
   comments; 5 presets under `stacks/`; `manifests/README.md` documents the
   v1 schema, the checksum-provenance policy and the deliberate per-target
   gaps; `testdata/` gained the crafted fixtures + `craft_fixtures.py` +
   README.
9. **Docs** — architecture: new "Runtime install pipeline (M1)" data-flow
   section + updated crate table + testing strategy; changelog Unreleased
   section; decisions D-014..D-018; tech_debt #10 closed, #18/#19/#20
   opened; roadmap M1 shipped section + re-order note (prompt pack M1-v1
   executed the downloader scope originally planned as M2; config-editor
   scope moves to the next milestone); README status + "What works in M1".
10. **Audit trail** — appended an addendum to the M0 session-3 log (its
    section headers predate the tightened guard; content unchanged,
    append-only) so `check_audit_trail.sh` passes for the whole repo.

## Files added / changed / deleted

- 47 files changed in the milestone commit: **31 added, 16 modified,
  0 deleted** (+ 2 files in the audit commit: session log, index row).
- Key added paths: `crates/downloader/src/{error,fetch,extract,install,
  progress,registry}.rs`, `crates/downloader/tests/install.rs`,
  `crates/core/src/preset.rs`, `crates/services/src/logtail.rs`,
  `crates/cli/tests/cli_m1.rs`, `manifests/{apache,nginx,mysql,mariadb,
  postgresql,mongodb,php,sqlite}.toml`, `stacks/{lamp,lemp,php-sqlite,
  php-postgresql,mean-ish}.toml`, `testdata/{zip-ok.zip,zip-slip-evil.zip,
  tarslip-evil.tar.gz,tarbz2-sample.tar.bz2,craft_fixtures.py,README.md}`.
- Key modified paths: `crates/core/src/catalog.rs`, `crates/services/src/
  plain.rs`, `crates/cli/src/lib.rs`, `docs/{architecture,changelog,
  decision,roadmap,tech_debt}.md`, `manifests/README.md`, `README.md`,
  `Cargo.toml`/`Cargo.lock` (workspace deps: tokio, reqwest (rustls),
  sha2, hex, zip, tar, flate2, lzma-rs, futures-util).

## Real test output

`cargo fmt --all -- --check` → clean (no output).

`cargo clippy --workspace --exclude langowanserver-app --all-targets -- -D warnings`:

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.67s
```
(`crates/app` excluded in this sandbox: no gdk-3.0/pkg-config — compiles in
CI, same limitation as M0.)

`cargo test --workspace --exclude langowanserver-app` (per-crate summary):

```text
test result: ok. 5 passed; 0 failed; ... finished in 0.17s   (cli tests/cli_m1.rs)
test result: ok. 3 passed; 0 failed; ... finished in 0.17s   (cli tests/cli_stack.rs)
test result: ok. 43 passed; 0 failed; ... finished in 0.01s  (core)
test result: ok. 9 passed; 0 failed; ... finished in 0.01s   (downloader lib)
test result: ok. 16 passed; 0 failed; ... finished in 0.02s  (downloader tests/install.rs)
test result: ok. 18 passed; 0 failed; ... finished in 5.36s  (services)
```
Total: **94 passed, 0 failed** across 21 test binaries
(awk total over `test result` lines: `TOTAL PASSED: 94`).

Cross-target checks:
- `cargo check -p langowanserver-core -p langowanserver-services --target
  x86_64-pc-windows-msvc` → `Finished` ✓
- `cargo check -p langowanserver-core -p langowanserver-services --target
  aarch64-apple-darwin` → `Finished` ✓
- `cli`/`downloader` cross-target check **deferred to CI**: the new
  rustls→ring dependency compiles C for the target, which needs MSVC /
  Apple toolchains not present in this sandbox. CI compiles windows/macos
  natively. Documented as a limitation, not hidden.

CI guard scripts run locally:
```text
audit-trail check: OK
referenced ids: 11 12 13 14
tech-debt check: OK
i18n check: OK
```

Real-install smoke tests (release build, real network):

```text
$ langowanserver install mysql --version 8.4.9 --manifests manifests --install-root /tmp/m1-smoke/runtimes
  resolving… target LinuxX64
  downloading… 76245672 / 76245672 bytes (100%)
  verifying… https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.9-linux-glibc2.17-x86_64-minimal.tar.xz
  extracting…
  installing… /tmp/m1-smoke/runtimes/mysql/8.4.9
  done: /tmp/m1-smoke/runtimes/mysql/8.4.9
installed `mysql` 8.4.9 → /tmp/m1-smoke/runtimes/mysql/8.4.9 (checksum verified)
```
- 399 MB extracted; `lib/libmysqlclient.so -> libmysqlclient.so.24`
  symlink created; `provenance.json` records url/sha256/target/date.
- First attempt (before the link-policy fix) failed with
  `archive entry 'mysql-8.4.9-…/lib/libmysqlclient.so' is a symlink` — the
  honest failure that triggered the extraction-policy fix above.

```text
$ langowanserver install sqlite --version 3.54.1 --variant cli-tools --manifests manifests --install-root /tmp/m1-smoke/runtimes
installed `sqlite` 3.54.1 [cli-tools] → /tmp/m1-smoke/runtimes/sqlite/3.54.1-cli-tools (checksum verified)
$ /tmp/m1-smoke/runtimes/sqlite/3.54.1-cli-tools/sqlite3 --version
3.54.1 2026-10-16 14:45:20 555e07ef33f69a0957d24d8e555b702464a131d6f1607f4c3c1e4551e8e6ca76 (64-bit)
```
(The extracted binary runs — exec bits preserved through zip extraction.)

Honesty errors, verbatim from the release CLI:
```text
error: `/tmp/m1-smoke/runtimes/mysql/8.4.9` is already installed — LangowanServer never overwrites an existing install; remove it or install a different version/variant
error: no runtime manifest for `foobar` — supported runtimes: apache, mariadb, mongodb, mysql, nginx, php, postgresql, sqlite (add a manifest under manifests/ first)
error: no --version given for `php` — available versions: 8.5.13 (LangowanServer never picks a version silently)
error: runtime `php` version `8.5.13` target `LinuxX64` has no package with variant `what` — available variants: (none)
```

`langowanserver presets` lists all five presets (LAMP / LEMP / MEAN-ish /
PHP + PostgreSQL / PHP + SQLite) with their runtime roles.

## Reality report

(a) **Truly works** (all verified by real command output):
- the full download→verify→extract→install pipeline against real official
  servers (MySQL 76 MB tar.xz + SQLite zip), incl. resume logic covered by
  tests with a Range-aware test server; checksum mismatch/corruption/
  truncation rejected before extraction; zip-slip archives (committed
  malicious fixtures) rejected with nothing escaping; resume-after-
  interrupt provably sends `Range: bytes=<len>`; mirror failover on network
  errors and hard-fail on a mirror serving different bytes; atomic install
  (no overwrite, provenance.json); progress events for every phase.
- 8 runtime manifests with real pinned checksums + provenance comments; 5
  presets validated against the registry; the `logs` command with
  rotation-aware following (controller now writes per-service logs);
  honesty errors for every unsupported case; presets listing.
- 94 tests green; fmt/clippy clean; core+services cross-target checks pass;
  all three CI guard scripts pass locally.

(b) **Partial**:
- Linux packages for apache/nginx/php/postgresql are *source* distributions
  (upstream ships no binaries): they download/verify/extract, but running
  them needs a build step (tech_debt #19).
- `install`/`presets` exist in the CLI only — the GUI install tab stays
  disabled (tech_debt #20); log-tail GUI wiring intentionally minimal per
  the prompt.
- Cross-target `cargo check` for cli/downloader deferred to CI (ring C
  dependency needs MSVC/Apple toolchains; core+services verified locally).

(c) **Missing** (deliberate, ledger-tracked):
- tar.bz2 extraction (explicit error, tech_debt #18); streaming xz decode
  (lzma-rs buffers in memory, same entry).
- MySQL Windows package (upstream 404) and PostgreSQL Windows/macOS
  packages (official-sources-only rule) — tech_debt #19.
- PHP extension installation (presets record intent only) — tech_debt #19.
- Stack presets are not yet turned into runnable `langowanserver.toml`
  stacks — the generation flow is planned on top of the installer.

(d) **Next 3 milestones in order** (per the prompt pack's momentum and the
updated roadmap): (1) source-build pipeline for source packages + native
service controllers spike → real services (tech_debt #19, #1); (2) GUI
install panel wired to the downloader with progress events (tech_debt #20);
(3) config-editing scope moved from the old M1 (tech_debt #11) together
with PID-reuse protection (tech_debt #3) and real stack control of
installed runtimes (roadmap M3).

## Decisions (mirror to docs/decision.md)

- D-014 downloader stack + failover semantics + loopback http exception.
- D-015 checksum provenance policy (official sidecar/JSON vs computed-from-
  official-download with citation; nothing invented).
- D-016 `windows-x86` as download-target only (PHP arch variants).
- D-017 per-service log files + blocking rotation-aware log-tail API.
- D-018 CLI install/presets data-dir resolution + never silently pick a
  version/variant.
All mirrored to `docs/decision.md` in the milestone commit.

## Tech-debt entries (mirror to docs/tech_debt.md)

- #10 **closed** (downloader implemented, M1 session log as proof).
- #18 opened: tar-bz2 unsupported + xz decodes in memory.
- #19 opened: manifest per-target gaps + source packages need a build step +
  PHP extensions not installable.
- #20 opened: GUI install tab still disabled.

## Deviations from the prompt

1. **Prompt pack re-order vs roadmap**: the executed M1 = the downloader
   scope the roadmap had planned for M2 (+ manifests originally planned for
   the old M1). The config-editor scope of the old roadmap M1 moves to the
   next milestone. Recorded in the roadmap with notes; no roadmap milestones
   were renumbered.
2. **CLI commands beyond the literal text**: the prompt names "progress
   events exposed to GUI and CLI" and an honesty error "lists supported
   runtimes" without naming an install command; `install` and `presets`
   CLI commands were added as the minimal surface that makes both real and
   testable. The GUI install tab was NOT enabled (still an honest disabled
   tooltip, tech_debt #20).
3. **Per-target manifest gaps**: MySQL (Windows 404 upstream) and
   PostgreSQL (official-sources-only ⇒ no EDB installers) ship without
   Windows/macOS packages; the installer reports the gap. Judged more
   honest than pinning unverifiable or third-party artifacts.
4. **Symlink policy refined mid-session**: the prompt asked for zip-slip
   protection; the first implementation rejected all links, which the real
   MySQL archive proved unusable. Links are now allowed when their resolved
   target stays inside the install directory — still zip-slip-safe
   (absolute/escaping targets rejected, unit-tested with the committed
   malicious fixtures).
5. **Audit-trail addendum to the M0 session-3 log**: that log predates the
   tightened guard (its headings differ); an append-only addendum with the
   canonical headers was appended (content unchanged) so the repo-wide
   guard passes.
6. **`windows-x86` added to `TargetOs`** beyond the original M0 enum to pin
   PHP's x86 builds (prompt: "arch variants"); download-target only.
