# AI Provider and Assistant Skill Integration Guide

This guide describes the expected structure for extending the KKTerm AI
Assistant. The first part covers adding AI **providers**: the Rust agent runner,
the TypeScript Settings/provider registry, and localization follow-up. The last
section covers bundled **Assistant Skills**. Built-in MCP tools are documented
separately in `docs/MCP.md`.

## Design boundary

KKTerm currently supports AI chat through the OpenAI-compatible request/response
runtime in `src-tauri/src/ai.rs`. A new provider is a small metadata adapter when
it can use that runtime: Chat Completions or Responses-style HTTP endpoints,
Bearer or API-key-header authentication, the shared tool-calling payload shape,
and the existing model/reasoning settings.

If a provider needs a different protocol, OAuth flow, SDK bridge, request schema,
or streaming format, do **not** force it into the OpenAI-compatible adapter. Add a
proper `AgentProvider` implementation in Rust and document the new runtime shape.
That is intentionally more than a one-file provider addition.

Z.ai and Moonshot AI use this metadata-adapter path. Their hosted endpoints are
OpenAI-compatible Chat Completions APIs with Bearer authentication and
OpenAI-compatible model lists, so they reuse the shared streaming, tool-calling,
approval, keychain, and model-refresh behavior.

Some OpenAI-compatible providers emit small Chat Completions streaming variants.
For example, Gemini's OpenAI-compatible SSE tool-call deltas may omit
`tool_calls[].index` even though OpenAI includes it; other compatible services
may vary harmlessly in SSE `data:` spacing, whether argument fragments arrive as
strings or JSON values, or when a tool-call id appears. Keep these compatibility
normalizations in `src-tauri/src/ai/streaming.rs` and lock them with recorded
SSE fixtures under `src-tauri/src/ai/fixtures/` instead of scattering
provider-specific request or parser code through provider metadata files.
When a provider returns opaque tool-call metadata that must be replayed in the
next request, preserve it on the shared `OpenAiToolCall` rather than losing it
during transcript normalization. Gemini 3 thinking models are the concrete case:
their OpenAI-compatible `tool_calls[].extra_content.google.thought_signature`
must be sent back on the assistant tool-call message before the tool result, or
Gemini rejects the next request with a 400 missing-thought-signature error.

GitHub Copilot uses `github-copilot-sdk` only as a runtime bridge to an installed
or path-resolved Copilot CLI. KKTerm must never bundle the Copilot CLI into the
app binary or installer. Keep the Cargo dependency on `github-copilot-sdk`
explicitly declared with `default-features = false`; do not enable the SDK's
`bundled-cli` feature, set build-time CLI embedding variables, or add a release
path that embeds Copilot CLI assets. The installer must stay lean, and Copilot
CLI availability should be resolved at runtime from user/system installation
state.

OpenAI and Anthropic can also be routed through their local coding CLIs when the
user enables the Settings toggles `settings.useCodexCli` or
`settings.useClaudeCli`. Cursor is a CLI-only provider: select the Cursor
provider and enable `settings.useCursorCli` to route through the local Cursor
Agent CLI (`cursor-agent` / `agent`). This is not the same runtime as the HTTP
provider adapters: KKTerm first tries an Agent Client Protocol (ACP) stdio
backend — registry adapters for Codex and Claude Agent, or the native
`agent acp` / `cursor-agent acp` server for Cursor. If the ACP adapter is not
available or fails to initialize, KKTerm falls back to the documented one-shot
vendor CLI commands (`codex exec`, `claude -p`, or Cursor `--print --mode=ask`
with a stdin prompt) using the vendor CLI's own cached authentication. Cursor's
fallback must stay in Ask mode and must never pass `--force`. The fallback is
strictly a setup-failure path: once the
ACP `session/prompt` turn has been dispatched, an error or timeout surfaces to
the user instead of re-running the same turn through the one-shot command,
because the ACP agent may already have streamed text or executed kkterm MCP
tools and a re-run would duplicate both. ACP stdio is treated as line-delimited
JSON-RPC with an idle timeout that resets on every received message, so long
agent turns that keep streaming updates (or wait on an in-app tool approval) do
not abort at a fixed wall-clock cutoff; agent-initiated requests are never
mistaken for responses even when their JSON-RPC ids collide with KKTerm's, and
unknown agent requests get a method-not-found reply whether their id is a
number or a string. ACP `session/update` notifications beyond assistant text —
thought chunks, tool-call lifecycle updates, and agent plans — are forwarded to
the same `reasoningDelta` / `toolCallStart` / `toolCallEnd` / `planUpdate`
stream events the native providers emit, so the Assistant work panel renders
CLI-backed turns with the same progress affordances. The API key field is disabled in these modes. Keep this
bridge conservative: use documented ACP or non-interactive CLI modes, avoid
passing KKTerm secrets through environment variables or prompt text, and do not
claim parity with KKTerm's native tool-calling loop unless ACP tool/client
capabilities have been explicitly implemented. ACP-backed CLI sessions attach
KKTerm's built-in `kkterm` MCP server so published safe tools such as
`kkterm.workspace.connections.create` can run through the same bridge used by
external MCP clients. If ACP setup fails and KKTerm falls back to the one-shot
CLI command path, the assistant must return suggestions instead of claiming it
called KKTerm tools.

## Context budgeting

All provider runtimes must route replayed conversation history through the shared
context-budget helper in `src-tauri/src/ai.rs` before building the final provider
request. The helper estimates each known provider/model family's context window
on every turn, but it preserves the original history until the estimated request
crosses the compaction trigger. Once triggered, it keeps the newest turns within a
conservative history budget, truncates oversized individual turns, and emits an
`agent.context_compacted` record to `aiassistant.debug.log` when older turns are
omitted. OpenAI-compatible HTTP providers, the GitHub Copilot SDK bridge, and
ACP/CLI prompts all use this same path so custom providers do not bypass
compaction.

After compaction, usage metadata is recalculated from the retained messages
rather than the original history. Replayed reasoning and compact tool
transcripts count against that retained budget. Provider requests also add an
approximate image cost and the transmitted file payload size when those
attachments are actually sent.

Treat model limits as operational guardrails, not product promises. Exact limits
can drift by model revision and custom OpenAI-compatible endpoints may proxy any
backend, so unknown or self-hosted models must use conservative approximate
defaults and should still preserve the newest user turn. When adding a curated
model family with a well-documented context window, update
`model_context_limit_tokens` and add a prompt/message-boundary regression test.

## Rust provider structure

Rust provider metadata lives under `src-tauri/src/ai/providers/` with one file per
provider. Each OpenAI-compatible provider file must:

1. Be named with snake_case matching the provider kind where possible, for example
   `azure_openai.rs` for `azure-openai`.
2. Import the shared provider metadata types from `super::super`.
3. Export `pub(super) fn provider() -> OpenAiCompatibleProvider`.
4. Fill only provider metadata: `provider_kind`, display `label`,
   `requires_api_key`, `endpoint_style`, `auth_style`, and `default_api`.
5. Avoid request-building or HTTP-client code in the provider file unless the
   provider truly needs a new runtime implementation.

Example shape:

```rust
use super::super::{
    OpenAiApiStyle, OpenAiAuthStyle, OpenAiCompatibleProvider, OpenAiEndpointStyle,
};

pub(super) fn provider() -> OpenAiCompatibleProvider {
    OpenAiCompatibleProvider {
        provider_kind: "example-provider",
        label: "Example Provider",
        requires_api_key: true,
        endpoint_style: OpenAiEndpointStyle::ChatCompletions,
        auth_style: OpenAiAuthStyle::Bearer,
        default_api: OpenAiApiStyle::Responses,
    }
}
```

Then update `src-tauri/src/ai/providers.rs`:

1. Add `mod example_provider;` with the other provider files.
2. Add a `match` arm in `provider_for(kind)` returning
   `Ok(example_provider::provider())`.

This explicit `mod` registration is required by Rust's static source layout. Do
not add `build.rs` code generation, `inventory`-style registration, dynamic
loading, or macro discovery only to make provider files auto-register; those are
not worth the complexity for KKTerm's current provider list. If the team later
chooses a plugin-style provider architecture, document that architecture first.

## Frontend provider registry structure

The Settings UI and frontend validation use `src/ai/providerRegistry/`. For a new
provider:

1. Add `src/ai/providerRegistry/<provider>.ts` exporting a single
   `AiProviderDefinition` constant.
2. Add the provider kind to `AiProviderKind` in `src/types.ts`.
3. Import and append the definition in `src/ai/providerRegistry/index.ts`.
4. Choose `settingsFields` from `src/ai/providerRegistry/shared.ts` rather than
   defining ad hoc field lists when possible.
5. Put durable provider defaults and curated/recommended model choices in
   `src/ai/providerRegistry/modelCatalog.ts`; keep exact/custom model IDs in the
   existing custom model input by setting `allowsCustomModel` appropriately.
6. Set `capabilities` accurately. Use `openAiCompatible` only when the Rust
   provider uses the shared OpenAI-compatible runtime.

Provider labels, API-key labels, and model labels in provider definitions are
currently treated as provider/product names. Any new explanatory user-facing text
outside those names must go through i18n.

### Model catalog review — 2026-12-07

The review below covers every registered provider and supersedes the
2026-09-16 review. Model IDs come from official documentation or public
provider catalogs (OpenRouter `/api/v1/models`, NVIDIA `/v1/models`, Ollama
Cloud `/api/tags`, OpenCode Go `/v1/models`); no authenticated inference
requests were made. Defaults change where a provider has superseded or retired
the previous default; a model already saved in settings is never rewritten.
Recommendations are chat/tool models compatible with the provider's current
KKTerm transport. Account, deployment, and proxy configuration still determine
actual access.

| Provider | Review result | Official sources |
| --- | --- | --- |
| OpenAI | Default moves to `gpt-6-luna` (OpenAI's efficient model and its replacement for the Nano tier). Recommend GPT-6.2 Astra / Sol (2026-11-17), GPT-6.1 Terra, and GPT-6 Luna; keep GPT-6 / 6.1 Sol, GPT-6 Astra, and GPT-5.6 as options. Withdraw `gpt-5`, `gpt-5-mini`, `gpt-5-nano`, `gpt-5-pro`, `o3`, `o3-pro` (shutdown 2026-12-11) and retarget `gpt-5.1` / `gpt-5.3-codex` replacements to `gpt-6.2-sol`. | [Models](https://developers.openai.com/api/docs/models), [Deprecations](https://developers.openai.com/api/docs/deprecations), [Changelog](https://developers.openai.com/api/docs/changelog) |
| Anthropic | Default moves to `claude-sonnet-5-5`. Recommend Fable 5.2, Opus 5.5, Sonnet 5.5, and Haiku 5.5 (all 1M context). Keep Fable 5.1 / 5, Opus 5, Sonnet 5, Opus 4.8, Sonnet 4.6, and the Haiku 4.5 snapshot; drop the undated `claude-haiku-4-5` alias, which the status table no longer lists. | [Models overview](https://platform.claude.com/docs/en/models/overview), [Deprecations](https://platform.claude.com/docs/en/about-claude/model-deprecations) |
| Cursor | No change; keep Auto. The CLI docs now redirect to Grok Build, and no stable model IDs are documented. | [Changelog](https://cursor.com/changelog) |
| OpenRouter | Default moves to `openai/gpt-6-luna`. Add GPT-6.2 Astra / Sol, GPT-6.1 Terra, Claude 5.5 / Fable 5.2, Gemini 4 Hydrogen / Carbon / Neon, Grok 4.7, Kimi K3.1 Pro, GLM-5.4, Qwen4 Max, MiniMax M4, MiMo-V2.6, Hy4, and Step 5. Remove IDs missing from the live catalog (`xiaomi/mimo-v2.5`, `xiaomi/mimo-v2.5-pro`, `qwen/qwen3.8-max`; Qwen3.8 Max is now `qwen/qwen3.8-max-0902`) and the retired DeepSeek V4 Flash aliases. | [Live model catalog](https://openrouter.ai/api/v1/models) |
| Z.ai | Default moves to `glm-5.4` (flagship, image input, 1M context, priced like GLM-5.2). Keep GLM-5.3 / 5.3 Flash / 5.2 recommended. GLM-5.3 now rejects `thinking.type: disabled`; KKTerm does not send it. | [GLM models](https://docs.z.ai/guides/llm), [Pricing](https://docs.z.ai/guides/overview/pricing) |
| Moonshot AI | Default moves to `kimi-k3.1-pro`; add `kimi-k3.1-pro-highspeed`; keep `kimi-k3`. Remove Kimi K2.7 Code / High-Speed and K2.6: unavailable to accounts registered after 2026-11-01 and retiring in late December 2026. | [Kimi model list](https://platform.kimi.ai/docs/models) |
| DeepSeek | No default change (`deepseek-flash`, now serving V4.1 Flash 1017). Stop suggesting the retired `deepseek-v4-flash` / `deepseek-v4-flash-vision-exp` aliases; the API still routes them to `deepseek-flash`. | [Models & pricing](https://api-docs.deepseek.com/quick_start/pricing), [Change log](https://api-docs.deepseek.com/updates/) |
| Gemini | Default moves from the routed `gemini-3.7-flash` alias to `gemini-3.8-flash`. Recommend Gemini 4 Hydrogen (Google's general-purpose default), Carbon (Pro tier), and Neon. Remove `gemini-2.5-flash` / `gemini-2.5-pro` (shut down 2026-12-01) and the routed 3.7 / 3.5 Flash aliases. `gemini-4-argon` is deprecated and not added. | [Models](https://aistudio.google.com/docs/models), [Deprecations](https://aistudio.google.com/docs/deprecations), [Latest model](https://aistudio.google.com/docs/latest-model) |
| Grok | Default moves to `grok-4.7` (500K context, image input), which xAI recommends for everything but media. Keep Grok 4.6 / 4.3 recommended and 4.5. | [Grok models](https://docs.grok.com/developers/models) |
| Azure OpenAI | Default moves to `gpt-6-luna`. Add GPT-6.2 Astra / Sol, GPT-6.1 Sol / Terra, and GPT-6 Astra / Luna / Sol, all listed in Foundry. Azure retirement dates are independent of OpenAI's, so GPT-5.4 Nano and GPT-5.3 Codex stay. | [Models sold by Azure](https://learn.microsoft.com/en-us/azure/foundry/foundry-models/concepts/models-sold-directly-by-azure), [Retirements](https://learn.microsoft.com/en-us/azure/foundry/openai/concepts/model-retirements) |
| LiteLLM | Default moves to `openai/gpt-6-luna`. Use the IDs LiteLLM documents (`openai/gpt-6.1-sol`, `anthropic/claude-haiku-5-5`, `xai/grok-4.5`, `gemini/gemini-3.8-flash`); the gateway's own configuration still decides access. | [OpenAI](https://docs.litellm.ai/docs/providers/openai), [Anthropic](https://docs.litellm.ai/docs/providers/anthropic), [Gemini](https://docs.litellm.ai/docs/providers/gemini), [xAI](https://docs.litellm.ai/docs/providers/xai) |
| GitHub Copilot | Add GPT-6.2 Astra / Sol, GPT-6.1 Sol / Terra, GPT-6 Luna, Fable 5.2, Opus 5.5, Sonnet 5.5, Haiku 5.5, and Gemini 4 Hydrogen. Remove GPT-5.6 Terra and Opus 5 (retired 2026-11-16), Fable 5, Haiku 4.5, Gemini 3.8 Flash, and Kimi K3 (retiring 2026-12-14), plus `gpt-5-mini` / `gpt-5.1-mini`, which are no longer in the supported table. Copilot IDs follow the dotted pattern; the refreshed account catalog remains the availability filter. | [Supported models](https://docs.github.com/en/copilot/reference/ai-models/supported-models), [Nov 13 deprecations](https://blog.github.com/changelog/2026-11-13-upcoming-deprecation-of-selected-github-copilot-models-in-december/), [Nov 16 deprecations](https://blog.github.com/changelog/2026-11-16-github-copilot-models-deprecated-on-november-16-2026/) |
| Ollama | Keep `gemma4` (no Gemma 5 yet); add `qwen4` (vision, tools). Remove the retired `qwen3-coder:480b-cloud` and the no-longer-listed `qwen3.5:122b-cloud` proxy tags. | [Library](https://ollama.com/library), [Cloud model lifecycle](https://docs.ollama.com/cloud/model-lifecycle) |
| Ollama Cloud | Rebuild from the live tag list: add GLM-5.4, Kimi K3.1 Pro, MiniMax M3.1 Flash, MiMo-V2.6 Pro / Flash, Hy4, Mistral Large 4, `gemma4:31b`, Nemotron 3 Ultra / Super, and `gpt-oss:20b`. Remove `deepseek-v4-flash:0731` and `qwen3-coder:480b` (retired), and `deepseek-v4-pro`, `minimax-m2.7`, `qwen3.5:122b`, and bare `gemma4`, which the tag list no longer serves. | [Cloud tags](https://ollama.com/api/tags), [Cloud search](https://ollama.com/search?c=cloud) |
| NVIDIA | Rebuild from the live catalog: add Nemotron 3.5 Super VL, Kimi K3.1 Pro, GLM-5.3 Flash, MiniMax M3.1 Flash, Mistral Large 4, Step 5 preview, and Nemotron 3.5 Bolt. Remove the DeepSeek V4 snapshots, Nemotron 3 Super / Nano 3 / Nano VL, and the Llama entries, which the catalog no longer lists. | [Live model catalog](https://integrate.api.nvidia.com/v1/models) |
| OpenCode Go | See the endpoint and session-routing section below. | [Go docs](https://opencode.ai/docs/go/), [Go models](https://opencode.ai/inference/go/v1/models) |
| OpenAI Compatible | Default moves to `gpt-6-luna`; examples move to GPT-6.2 Astra, Sonnet 5.5, Fable 5.2, Gemini 4 Hydrogen, and Grok 4.7. Actual model IDs depend on the gateway. | — |

### OpenCode Go endpoint and session routing — 2026-12-07

OpenCode Go moved from `https://opencode.ai/zen/go/v1` to
`https://opencode.ai/inference/go/openai/v1` for Chat Completions; the model
list is at `https://opencode.ai/inference/go/v1/models` and also at `/models`
below the Chat Completions base. Authentication is still a Bearer OpenCode API
key. Go now rejects chat requests that lack an `x-opencode-session` header
(HTTP 400 `MissingSessionID`) and asks clients to identify themselves in
User-Agent instead of a generic HTTP library
([Go docs](https://opencode.ai/docs/go/)).

- `with_provider_session_headers` adds `User-Agent: KKTerm/<version>` and
  `x-opencode-session` to OpenCode chat requests only. The session id is the
  Assistant chat thread id (`AgentRunRequest.conversationId`) so every turn of a
  conversation shares it; other callers get a random per-run id.
- `validate_ai_provider_settings` rewrites a saved OpenCode endpoint equal to
  the old Zen path. The endpoint is not user-editable, so any saved value is a
  previous release's default.
- The curated catalog now lists Go's current Chat Completions models. Retired
  Go IDs (Kimi K2.6 / K2.7 Code, DeepSeek V4 Flash / Vision Exp, GLM-5.2,
  Hy4 preview, Hy3, LongCat-2.0, MiMo-V2.5, Qwen3.6 Plus, MiniMax M2.7) were
  removed. Free "contributor" models are excluded because Go marks them as
  trained on user data.

New multimodal recommendations must pass the backend image-input gate as well as
the frontend catalog flag. Keep text-only DeepSeek V4 and GLM-5.3 distinct from
their vision variants. Context budgeting uses the hosted limit when it differs:
MiniMax M3 is 512K on Ollama Cloud, and Nemotron 3.5 Lightning is 256K on
OpenRouter versus NVIDIA's documented 1M maximum.

## Persisted settings and secrets

Provider metadata stored in SQLite is non-secret. API keys remain in the OS
keychain under provider-specific AI API key owners. When adding settings:

1. Extend `AiProviderSettings` in both `src-tauri/src/storage.rs` and
   `src/types.ts`.
2. Add frontend defaults in `src/app-defaults.ts` and provider normalization in
   `src/ai/providers.ts`.
3. Keep secrets out of SQLite. Do not add provider-specific API-key fields to the
   durable settings table unless the storage model is redesigned.
4. Add or update storage tests that round-trip the new persisted setting.

The Assistant's Web Search provider follows the same secret boundary. Exa is
the default and calls `https://mcp.exa.ai/mcp?tools=web_search_exa` anonymously
when no key is stored. An optional Exa API key is stored under the dedicated
`exa-search-api-key:exa-search` secret reference and is sent only as the
`x-api-key` header to use the user's higher Exa limits. The regular Exa REST
Search API is not the anonymous path; keep the hosted MCP transport for keyless
search.

`useCodexCli`, `useClaudeCli`, and `useCursorCli` are non-secret booleans. They
are only honored for `openai`, `anthropic`, and `cursor` respectively;
validation clears them for other providers. CLI paths remain optional
non-secret overrides, while CLI auth material stays owned by the vendor CLI.

The generic `openai-compatible` provider exposes `apiMode` so users can choose
Chat Completions or Responses request mode for custom endpoints. The backend
honors this setting only for the generic provider; provider-specific adapters
continue to use their registered default API mode.

The insecure TLS setting is intentionally a provider setting, not a global HTTP
setting. It is off by default and is applied only to AI provider HTTP clients.
The generic `openai-compatible` provider also has a non-secret `extraHeaders`
setting shown as a name/value row editor. The frontend parses legacy
comma-separated `key=value` values, such as `sid=1, "env"="3"`, into rows and
serializes edits back to that backend-compatible format. Recognizable
authorization, token, secret, password, and API-key values are masked by
default with a temporary reveal control; this masking is UI-only. Those
headers are sent with OpenAI-compatible chat, streaming, and model-list
requests for that provider only.

Assistant tool settings are also persisted as non-secret AI provider settings.
`toolPermissionMode` controls whether mutating assistant tools are blocked in
Prompt mode or allowed to execute automatically in Allow All mode. `assistantTools`
controls individual tool families such as web search, shell, Dashboard,
Connections, and Live Sessions. These settings do not grant access to secrets;
Connection passwords, website passwords, SSH passphrases, and AI API keys remain
keychain-owned and are not exposed to tool results.

When changing assistant tools, update both OpenAI-compatible runtime paths in
`src-tauri/src/ai.rs`: Chat Completions-style providers and Responses-style
providers both receive the registered JSON schemas. Mutating tools must be added
to the permission gate so Prompt mode returns a structured `permissionRequired`
result instead of executing. Live Session tools should route through the frontend
bridge because their targets are mounted workspace surfaces, not durable backend
Connection records.

## Localization checklist

For every new user-visible Settings string:

1. Add the English key to `src/i18n/locales/en.json`.
2. Use `t()`/`useTranslation()` in React or `i18next.t()` in pure helpers.
3. Add one `docs/localization_todo/<namespace>.<keyPath>.md` file per new or
   changed English key unless every non-English locale is updated intentionally in
   the same change.

## Assistant Skills

KKTerm ships local Assistant Skills as `SKILL.md` folders under
`assistant-skills/`. They are lightweight workflow guides for the in-app AI
Assistant.

KKTerm ships local Assistant Skills as `SKILL.md` folders under `assistant-skills/`.
They are lightweight workflow guides for the in-app AI Assistant.

### Runtime model

- Packaged skills are bundled as Tauri resources.
- On first skill list or invocation, KKTerm copies missing bundled skill folders into the user app-data folder: `assistant-skills/`.
- Existing user skill folders are not overwritten, so users can edit or replace bundled starter skills.
- Settings -> AI Assistant -> Assistant Skills lists the app-data folder contents.
- Users can open the skills folder, open one skill folder directly, refresh the list, and enable or disable each valid skill.
- The AI Assistant sees enabled skill metadata in the system prompt, decides whether a skill is relevant, and invokes `assistant_use_skill` to load the full `SKILL.md` instructions on demand.
- When a skill is actually loaded, the assistant message work panel shows green `ai.skillInvoked` status text.
- v1 loads instruction text only. `scripts/`, `references/`, and other skill resources are not executed or loaded automatically.
- There is no keyword trigger matcher in the app. Selection is model-driven through the skill invocation tool.

### Skill format

Each skill folder must be named exactly like the `name` field and contain `SKILL.md`:

```markdown
---
name: ssh-troubleshooter
description: Diagnose SSH Connection failures, tmux resume problems, host key warnings, authentication errors, ProxyJump issues, and SFTP-over-SSH startup problems in KKTerm.
---

# SSH Troubleshooter

Use this skill when...
```

Validation rules:

- `name`: lowercase ASCII letters, digits, and hyphens, 1-64 characters.
- `description`: non-empty, at most 1024 characters, no angle brackets.
- Folder name must match `name`.
- Body must contain non-empty instructions.
- Instructions are truncated to 16,000 characters before prompt injection.

### Bundled starter skills

- `dashboard-widget-builder`: Dashboard AI Created Widget creation, repair, layout, data, secrets, and visual polish.
- `dashboard-widget-designer`: Dashboard AI Created Widget visual design, hierarchy, polish, states, and redesign critique.
- `dashboard-data-visualization`: Dashboard metrics, charts, health states, trends, timelines, logs, and data integrity.
- `desktop-accessibility-ui`: Accessible desktop UI and widget review for readability, focus, contrast, motion, and non-color status cues.
- `dns-dhcp-troubleshooter`: DNS lookup, split DNS, stale cache, DHCP lease, gateway, and resolver diagnosis.
- `firewall-port-troubleshooter`: Firewall, NAT, listener, blocked port, and service binding diagnosis.
- `network-connectivity-troubleshooter`: General reachability, routing, gateway, VPN, proxy, packet loss, latency, and MTU diagnosis.
- `remote-desktop-helper`: RDP/VNC setup, screenshots, input, focus, sizing, and troubleshooting.
- `sftp-transfer-helper`: SFTP browsing, upload/download planning, conflicts, permissions, and paths.
- `ssh-troubleshooter`: SSH Connection, authentication, host key, ProxyJump, tmux, and SFTP startup diagnosis.
- `terminal-command-planner`: Safe terminal command planning for local shells, SSH, PowerShell, Command Prompt, WSL, and diagnostics.
- `tls-certificate-troubleshooter`: TLS, HTTPS certificate, hostname mismatch, chain, trust root, SNI, and WebView2 URL Connection diagnosis.

### Adding bundled skills

1. Add `assistant-skills/<skill-name>/SKILL.md`.
2. Add the file to `src-tauri/tauri.conf.json` under `bundle.resources`.
3. Run `cargo test --manifest-path src-tauri/Cargo.toml assistant_skills --lib`.
4. Update `docs/manual/13-ai-assistant.md` and `docs/manual/15-settings.md` when user-facing behavior changes.

## OpenAI API retirement notice (2026-10-01)

Official source: https://developers.openai.com/api/docs/deprecations (verified 2026-10-03).

| OpenAI API model | Shutdown | Recommended replacement |
| --- | --- | --- |
| `gpt-5.4-nano` | 2027-04-01 | `gpt-6-luna` |
| `gpt-5.1` | 2027-04-01 | `gpt-6-sol` |
| `gpt-5.3-codex` | 2027-04-01 | `gpt-6-sol` |

Release notes use `gpt-6-luna` through the existing Responses API. OpenAI
suggestions include the replacement models and omit these three deprecated IDs,
even in refreshed Show All lists. Explicit saved/custom IDs remain selectable;
KKTerm does not silently rewrite existing settings. Users should select the
replacement before shutdown; an explicit retired ID can still fail at the API.
The assistant's existing GPT-5.6 Luna default is unchanged. OpenAI's HTTP adapter
already uses Responses, as recommended for GPT-6 function calling:
https://developers.openai.com/api/docs/models/gpt-6-luna and
https://developers.openai.com/api/docs/models/gpt-6-sol.

Matching is exact: `gpt-5.1-mini` is not covered by this notice. Azure deployment
names and GitHub Copilot SDK IDs have independent availability; this notice does
not assign a shutdown date or substitute an OpenAI API ID for either provider.
Their existing Nano/Codex suggestions remain separate, non-recommended options;
Copilot uses its refreshed SDK list for curated availability. Check the provider's
own availability before changing a deployment or SDK model selection.
