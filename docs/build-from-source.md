# Building from source

LangowanServer is a plain Rust workspace: one `cargo build` per OS, plus
system libraries for the desktop shell. No Node.js, no code generation step,
no C++ toolchain.

> Prefer not to build at all? See **"Build on GitHub instead"** at the end —
> the `artifacts.yml` workflow produces ready-to-use binary packages as run
> artifacts on all three OS.

## Prerequisites (all OS)

- **Rust** stable ≥ 1.92 (`rustup default stable`). One workspace, one
  command builds everything.
- Git (to clone).

## Linux (x86_64; aarch64 supported by the same recipe)

Desktop-shell system libraries (Debian/Ubuntu names — see the note below for
other families):

```bash
sudo apt update
sudo apt install -y build-essential curl wget file \
  libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
  librsvg2-dev libxdo-dev libssl-dev
```

Build and run:

```bash
cargo build --release --workspace
# CLI
./target/release/langowanserver --help
./target/release/lsrv --stack examples/dev-stack.toml status
# Desktop shell (needs a display session)
./target/release/langowanserver-app
```

CLI-only machines (servers/CI) can skip the GTK/WebKit libraries and build
just the headless parts:

```bash
cargo build --release -p langowanserver-cli
```

> Note on package names: the libraries above are the Tauri v2 prerequisites
> on Debian/Ubuntu. Fedora/RHEL equivalents: `webkit2gtk4.1-devel`,
> `gtk3-devel`, `libappindicator-gtk3-devel`, `librsvg2-devel`, `libxdo`
> (via copr for some), `openssl-devel`; Arch: `webkit2gtk-4.1`, `gtk3`,
> `libappindicator-gtk3`, `librsvg`, `xdotool`. M0's CI uses Ubuntu 22.04
> with the apt list above (verified set); other distros are documented but
> not CI-verified yet.

## macOS (13+, x64 and aarch64)

```bash
xcode-select --install          # CLT provides the linker/SDK
cargo build --release --workspace
./target/release/langowanserver-app
```

No extra system libraries are required. Universal binaries (`x86_64` +
`aarch64` merged) are a packaging milestone (M7/M8, tech_debt #8); today a
per-arch build works everywhere.

## Windows (10+ x64, MSVC)

1. Install **Rustup** with the `x86_64-pc-windows-msvc` toolchain
   (`rustup default stable-x86_64-pc-windows-msvc`).
2. Install **Microsoft Visual Studio 2022 Build Tools** (workload:
   "Desktop development with C++") — needed by the MSVC linker.
3. Optionally install **WebView2** (Windows 11 and updated Windows 10 ship
   it; Tauri uses the system WebView2).
4. Build:

```powershell
cargo build --release --workspace
.\target\release\langowanserver.exe --help
.\target\release\langowanserver-app.exe
```

Windows-on-ARM: compiles as `aarch64-pc-windows-msvc` in principle, but it
is **experimental** — not promised, not CI-tested (roadmap M8 review).

## Development checks (what CI runs)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The CLI integration tests start real processes (`sleep` on Unix, `ping` on
Windows) and skip themselves when those helpers are missing.

## Regenerating the app icons

Icons are generated (not hand-drawn assets):

```bash
python3 scripts/gen_icons.py crates/app/icons   # from repo root; needs Pillow
```

## Data the app writes (so you can clean it)

- `<stack_dir>/.langowanserver/run/*.pid` — pid files (safe to delete while
  services are stopped)
- Windows/macOS/Linux app data dir
  (`dev.langowanserver.desktop` identifier): `locale.txt` (locale choice)
  and, from M2 on, downloaded runtimes under a versioned data dir

## Build on GitHub instead

1. Fork/clone the repo on GitHub.
2. Actions → **artifacts** (`.github/workflows/artifacts.yml`) → *Run
   workflow*.
3. The run produces per-OS packages as workflow artifacts (raw release
   binaries + docs + licenses). Signed installers arrive with M7
   (tech_debt #7); tagged commits additionally produce draft releases with
   SHA256SUMS via `release.yml`.
