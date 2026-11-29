<!-- Template for PRs that add or change plugin manifests (plugins/**/*.toml).
     The schema lives in docs/plugin-development.md (PLAN for M5); the
     security model is normative already — docs/adr/ADR-0005. -->

## Plugin identity

- File added/changed: `plugins/tools/<id>.toml` or `plugins/templates/<id>.toml`
- `id` (must equal the file name, slug `^[a-z][a-z0-9_-]{0,63}$`):
- Kind: tool / template
- Platforms claimed:

## Manifest checklist (hard rules — CI also enforces)

- [ ] Closed schema: no fields outside docs/plugin-development.md; no `script`/`command`/`hook`/`binary` keys (ADR-0005)
- [ ] Every URL is `https://` and points at an official source
- [ ] Every download entry carries a 64-hex SHA-256 that matches the artifact (paste verification command output below)
- [ ] `kind = "tool"`: every claimed OS has a `launch` entry; only `{project_dir}` substitution used
- [ ] `kind = "template"`: declared files are inert (no executables in the tree unless they are the upstream product itself)

## i18n

- [ ] `plugin-<id>-description` (+ any other keys) added to **every** file in locales/ — including en and id
- [ ] `bash .github/scripts/check_i18n.sh` passes

## Reviewer notes

- Upstream project page / license:
- Why this plugin fits the product scope (docs/masterplan.md):

## Verification output (paste)

```text
# sha256sum of any referenced artifact, and output of the schema check
```
