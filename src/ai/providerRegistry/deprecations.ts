import type { AiProviderKind } from "../../types";

// OpenAI API deprecation notices (2026-06-11 and 2026-10-01). Do not apply to
// Azure deployments, Copilot SDK model IDs, compatible gateways, or similarly
// named variants. Source: https://developers.openai.com/api/docs/deprecations
export const OPENAI_MODEL_DEPRECATIONS = {
  "gpt-5": { replacement: "gpt-6.2-sol", shutdownDate: "2026-12-11" },
  "gpt-5-mini": { replacement: "gpt-6.1-terra", shutdownDate: "2026-12-11" },
  "gpt-5-nano": { replacement: "gpt-6-luna", shutdownDate: "2026-12-11" },
  "gpt-5-pro": { replacement: "gpt-6.2-sol", shutdownDate: "2026-12-11" },
  o3: { replacement: "gpt-6.2-sol", shutdownDate: "2026-12-11" },
  "o3-pro": { replacement: "gpt-6.2-sol", shutdownDate: "2026-12-11" },
  "gpt-5.4-nano": { replacement: "gpt-6-luna", shutdownDate: "2027-04-01" },
  "gpt-5.1": { replacement: "gpt-6.2-sol", shutdownDate: "2027-04-01" },
  "gpt-5.3-codex": { replacement: "gpt-6.2-sol", shutdownDate: "2027-04-01" },
} as const;

export function isDeprecatedProviderModel(providerKind: AiProviderKind, modelId: string) {
  return providerKind === "openai" &&
    Object.prototype.hasOwnProperty.call(OPENAI_MODEL_DEPRECATIONS, modelId.trim().toLowerCase());
}
