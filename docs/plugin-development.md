# Plugin development guide

> **Status: PLAN, not shipped.** The plugin system is milestone M5 work —
> `crates/plugins` is a skeleton whose entry points return
> `unimplemented!("tech_debt #12")`. This document fixes the contract early
> so manifest authors and reviewers can prepare; nothing here executes yet.
> The security model is normative already (ADR-0005).

## What a plugin is

A plugin is **one TOML manifest** — never code. Two kinds exist:

- **Tool** — an external desktop application or CLI already installed on the
  user's machine (HeidiSQL, Notepad++, VS Code, Git CLI, GitHub Desktop,
  per-OS terminal). LangowanServer launches it with the project folder and
  the stack PATH injected (Laragon-style). Launch-only.
- **Template** — a project scaffold (file tree, e.g. PHP native,
  WordPress, Laravel), declared as files or as a checksum-verified archive
  fetched through the downloader (ADR-0002 pipeline).

Both live in the repository under `plugins/tools/*.toml` and
`plugins/templates/*.toml`; user-installed manifests land in the app data
dir and can override bundled ones.

## Manifest schema (v1 — target for M5)

```toml
# plugins/tools/vscode.toml
id = "vscode"                 # slug: ^[a-z][a-z0-9_-]{0,63}$ (validated like core ids)
kind = "tool"                 # "tool" | "template"
display_name = "Visual Studio Code"

# Which executable to launch. The FIRST match wins per OS.
# Windows: %LOCALAPPDATA%\Programs\Microsoft VS Code\Code.exe
[launch]
windows = ["Code.exe"]        # resolved via PATH (or absolute path)
macos = ["/Applications/Visual Studio Code.app/Contents/MacOS/Code"]  # example shape
linux = ["code"]

# Optional launch arguments; {project_dir} is the only substitution token.
args = ["{project_dir}"]

# Optional: prepend the stack tool dirs to PATH for the child process
inject_stack_path = true

# Where this tool makes sense; a manifest with no os table is all-OS.
[[os.availability]]
os = "windows-x64"
os = "macos-x64"
os = "linux-x64"

# i18n: description lives in locales/<lang>.ftl under plugin-<id>-description
i18n.description_key = "plugin-vscode-description"

# Optional download section — for tools shipped by third parties that we
# only fetch, verify and place; never execute content of our own.
[download]
url = "https://example.com/tool.tar.gz"   # https only (ADR-0002)
sha256 = "0123…"                           # 64 hex chars, validated
archive = "tar-gz"
```

Template manifests use the same identity block plus:

```toml
kind = "template"
[source]
files = ["index.php", "public/.htaccess"]        # inline tree, or…
# …or a checksum-verified archive (goes through the M2 downloader):
# url = "https://…", sha256 = "…", archive = "zip", strip_components = 1
placeholders = [{ key = "project_name", applies_to = "**/config.php" }]
```

## Validation rules (CI + app agree)

1. `id` must match the shared slug pattern; file name must equal `id`.
2. Any `url` must be `https://`; any `sha256` must be 64 hex chars.
3. `kind = "tool"` requires a per-OS `launch` entry for every OS it claims
   availability on.
4. Keys referenced by `i18n.*_key` must exist in **every** locale file
   (same parity rule as UI strings — the i18n CI check covers plugin keys).
5. No manifest may contain a `script`, `command`, `hook` or similar
   execution field. The CI schema check **rejects unknown fields** — a
   manifest with an unexpected key is a hard error, not a warning. This is
   the load-bearing rule of ADR-0005.

## Lifecycle

- **Bundled** manifests ship in the repo and are immutable between
  releases.
- **User** manifests are added through the plugin gallery (M5) or by
  dropping files into the app data dir; each one shows its source file and
  full content in the gallery before it can be enabled.
- **Enable/disable** state is stored per user in the app data dir; disabling
  removes launch entries from the dashboard/project menus. Nothing else.
- **Launch** (tools only): resolve executable → verify the declared file
  exists (no PATH probing beyond the documented lookup) → spawn detached
  with `args` (only `{project_dir}` substituted) → done. LangowanServer
  never inspects, patches or updates the tool.

## How to propose a plugin (contribution flow)

1. Copy `PR template: plugin_manifest.md` (`.github/PULL_REQUEST_TEMPLATE/`).
2. Add your manifest under `plugins/tools/` or `plugins/templates/`.
3. Add `plugin-<id>-description` (+ any other keys) to **all** locale files.
4. CI validates schema, https/sha256 rules, i18n parity, slug/file match.
5. A maintainer reviews the manifest content itself — that review *is* the
   security boundary.

## Testing a plugin locally (M5, once implemented)

```bash
langowanserver plugin list        # validate + list (planned)
langowanserver plugin check plugins/tools/vscode.toml
langowanserver plugin enable vscode
langowanserver plugin launch vscode --project ./my-site
```

Until M5, `crates/plugins::load_manifest` returns
`unimplemented!("tech_debt #12")` — the schema above is the spec the
implementation will be held to.
