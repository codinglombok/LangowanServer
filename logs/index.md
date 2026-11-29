# LangowanServer — session log index

One row per development session (append-only). Rules and the required log
format live in `docs/execution-guide.md`; CI enforces that every row
references an existing log file and that milestone commits have rows here.

| Date (UTC) | Session | Milestone | Commit | Log file | Outcome |
| --- | --- | --- | --- | --- | --- |
| 2026-11-27 | 1 | M0 | `f5211dc08dc59f4d6033e1c2c3efa233f9908442` | [logs/2026_11_27-17-24-22_langowanserver_sesi-M0_generate.log.md](2026_11_27-17-24-22_langowanserver_sesi-M0_generate.log.md) | shipped — 47 tests green, clippy/fmt clean, cross-target checks pass; crates.io name free, GitHub name taken by an empty repo (see log) |
| 2026-11-27 | 2 | M0 | `d3f954b` (code unchanged) | [logs/2026_11_27-20-41-23_langowanserver_sesi-M0_generate.log.md](2026_11_27-20-41-23_langowanserver_sesi-M0_generate.log.md) | restore + re-verification — snapshot with .git recovered, toolchain reinstalled, 47/47 tests, clippy/fmt/cross-targets/guards green, CLI smoke + browser locale checks pass; zero product-code changes |
| 2026-11-28 | 3 | M0 | see `git log` (tip after this session) | [logs/2026_11_28-21-27-00_langowanserver_sesi-M0_generate.log.md](2026_11_28-21-27-00_langowanserver_sesi-M0_generate.log.md) | acceptance audit vs masterprompt — 47/47 checks pass; real gap found & fixed (disabled-tab tooltip was never wired; `data-i18n-title` added, browser-verified); gates green (47 tests, clippy, fmt, guards), CLI smoke + error paths verified |
