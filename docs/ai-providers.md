# AI providers — setup guide for the optional AI panel

> **Status: PLAN, not shipped.** The AI assistant panel is milestone M9;
> `crates/aichat` is a skeleton whose entry point returns
> `unimplemented!("tech_debt #14")`. This guide fixes the configuration
> model early and documents how *any* provider will plug in. The panel is
> optional, off by default, and never sends anything anywhere without the
> user configuring a provider themselves.

## Design rules (normative already)

1. **Provider-agnostic.** The panel speaks the OpenAI **chat-completions
   compatible** request/response shape, because it is the de-facto standard
   supported natively by most providers and by every local-runtime server
   (Ollama, LM Studio, llama.cpp's server, vLLM, …). Providers that need a
   different wire format get a small adapter behind the same internal trait.
2. **User-configured only.** No built-in keys, no bundled accounts, no
   telemetry. Empty config = hidden panel.
3. **Local-first.** A local endpoint (Ollama/LM Studio on `localhost`) is a
   first-class citizen — the assistant must be fully usable offline.
4. **Suggestions are drafts.** Assistant output is a *manifest draft* shown
   for review; nothing is written to disk without the user pressing Save
   (and the result re-validated like any hand-written manifest).

## Configuration (planned shape)

Stored in the app data dir as `ai-provider.toml` (never committed):

```toml
enabled = false                      # the panel is hidden unless true
name = "ollama-local"                # any label
base_url = "http://localhost:11434/v1"  # OpenAI-compatible base
model = "qwen2.5-coder:7b"           # model id as the provider names it
api_key = ""                         # empty for local servers; never logged
timeout_secs = 60
```

Planned panel flow: Settings → AI assistant → pick provider preset or
"custom OpenAI-compatible" → paste base URL/model/key → Test connection →
enable.

## Presets (base URLs are examples — verify against the provider's current docs)

| Preset | Typical base URL | API key | Official docs |
| --- | --- | --- | --- |
| Ollama (local) | `http://localhost:11434/v1` | not required | https://github.com/ollama/ollama/blob/main/docs/api.md |
| LM Studio (local) | `http://localhost:1234/v1` | not required | https://lmstudio.ai/docs/app/api |
| OpenAI | `https://api.openai.com/v1` | required | https://platform.openai.com/docs/api-reference |
| Anthropic | native API (adapter, not OpenAI shape) | required | https://docs.anthropic.com/en/api/getting-started |
| Google Gemini | OpenAI-compatible endpoint (see docs) | required | https://ai.google.dev/gemini-api/docs |
| Mistral | `https://api.mistral.ai/v1` | required | https://docs.mistral.ai/ |
| OpenRouter | `https://openrouter.ai/api/v1` | required | https://openrouter.ai/docs |
| Groq | `https://api.groq.com/openai/v1` | required | https://console.groq.com/docs/ |

Base URLs above are the *commonly documented* values, listed so users know
what to expect — the authoritative value is always the provider's own
documentation page (linked), because endpoints and model names change. M9
will re-verify each before shipping the preset list.

## What the assistant may and may not do (M9 contract)

May: answer questions about the user's stack; draft manifests (runtime
versions, tool plugins, templates) from natural-language descriptions;
explain a config diff.

May not: execute anything; edit files directly; send stack data to the
provider beyond the explicitly composed prompt (a review step shows exactly
what will be sent); run without `enabled = true`.

## Prompt-pack note for contributors

If you add a provider preset, you add: one table row here (with the official
docs link), one preset block in the M9 settings UI, and nothing else. Any
provider needing more than a base URL + key + model is an adapter PR with
its own ADR note in `docs/decision.md`.
