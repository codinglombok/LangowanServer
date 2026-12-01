# testdata — crafted archives for the downloader tests

Committed fixtures used by `crates/downloader` (checksum verify, zip-slip,
archive-kind tests). Regenerate with `python3 testdata/craft_fixtures.py`
(stdlib only). The fixtures are harmless text archives; they are only
dangerous to a *naive* extractor, which is exactly what the tests prove
ours is not.

| File | Purpose |
| --- | --- |
| `zip-ok.zip` | benign zip (file + nested `bin/tool.sh`, deflate) — valid-checksum installs, resume, mirrors |
| `zip-slip-evil.zip` | `..` traversal entry + absolute-path entry + symlink to `/etc/passwd` — must be rejected |
| `tarslip-evil.tar.gz` | tar.gz with a `..` traversal entry and a symlink to `/etc/passwd` — must be rejected |
| `tarbz2-sample.tar.bz2` | valid tar.bz2 — extraction must fail with the explicit `UnsupportedArchive` error (tech_debt #18) |

Real runtime distributions legitimately contain *internal* symlinks
(`lib/libmysqlclient.so -> libmysqlclient.so.24`); the extractor creates
those while rejecting links that resolve outside the install directory
(verified against the real MySQL 8.4.9 archive — see the M1 session log).
