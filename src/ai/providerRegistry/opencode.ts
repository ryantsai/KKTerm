import { HOSTED_PROVIDER_SETTINGS_FIELDS, STANDARD_REASONING_EFFORTS } from "./shared";
import type { AiProviderDefinition } from "./types";

export const opencodeProvider: AiProviderDefinition = {
  kind: "opencode",
  label: "OpenCode Go",
  baseUrl: "https://opencode.ai/inference/go/openai/v1",
  defaultModel: "kimi-k3",
  defaultReasoningEffort: "medium",
  reasoningEfforts: [...STANDARD_REASONING_EFFORTS],
  requiresApiKey: true,
  allowsCustomBaseUrl: false,
  allowsCustomModel: true,
  apiKeyLabel: "OpenCode API key",
  apiKeyUrl: "https://opencode.ai/console",
  modelListStrategy: "openAiCompatible",
  modelOptions: [
    { id: "kimi-k3", label: "Kimi K3", supportsImageInput: true },
    { id: "kimi-k3.1-pro", label: "Kimi K3.1 Pro", supportsImageInput: true },
    { id: "deepseek-v4.1-flash", label: "DeepSeek V4.1 Flash", supportsImageInput: true },
    { id: "deepseek-v4-pro", label: "DeepSeek V4 Pro", supportsImageInput: false },
    { id: "glm-5.4", label: "GLM-5.4", supportsImageInput: true },
    { id: "glm-5.3", label: "GLM-5.3", supportsImageInput: false },
    { id: "minimax-m4", label: "MiniMax M4", supportsImageInput: true },
    { id: "mimo-v2.6-pro", label: "MiMo-V2.6 Pro", supportsImageInput: true },
    { id: "hy4", label: "Hy4", supportsImageInput: true },
  ],
  settingsFields: HOSTED_PROVIDER_SETTINGS_FIELDS,
  capabilities: ["chat", "imageInput", "streaming", "toolCalling", "mcpReady", "openAiCompatible"],
};
