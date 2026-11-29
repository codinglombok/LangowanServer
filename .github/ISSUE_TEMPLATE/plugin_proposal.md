---
name: Plugin proposal
about: Propose a declarative plugin manifest (tool or template)
title: "[plugin] "
labels: plugin
assignees: ""
---

<!-- Read docs/plugin-development.md first — it describes the manifest
     schema (PLAN for M5) and the security rules of ADR-0005. PRs should use
     the plugin_manifest PR template. An issue here is for discussing the
     proposal before writing the manifest. -->

**Plugin kind**

- [ ] Tool (launch an external application/CLI already installed locally)
- [ ] Template (project scaffold: file tree or checksum-verified archive)

**Identity**

- Proposed `id` (slug: `^[a-z][a-z0-9_-]{0,63}$`, must match the file name):
- Display name:
- Which OS it makes sense on (windows-x64 / windows-arm64 / macos-x64 /
  macos-arm64 / linux-x64 / linux-arm64):

**What it does**

- For a tool: what executable it launches, with what arguments (only
  `{project_dir}` may be substituted), and whether the stack PATH injection
  is wanted.
- For a template: what files it creates, and whether it needs a remote
  archive (URL + SHA-256, https only).

**Security self-check (ADR-0005)**

- Does the manifest contain anything executable? (It must not.)
- Does the download URL point at an official source?
- Does every i18n key you need exist in **all** locale files?

**Anything else**

Links: upstream project page, license of the tool, existing similar plugins.
