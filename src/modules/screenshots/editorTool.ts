export const EDITOR_TOOL_IDS = [
  "pan",
  "select",
  "pencil",
  "arrow",
  "rectangle",
  "ellipse",
  "text",
  "mosaic",
  "crop",
] as const;

export type EditorTool = (typeof EDITOR_TOOL_IDS)[number];

const DEFAULT_EDITOR_TOOL: EditorTool = "arrow";
const EDITOR_TOOL_STORAGE_KEY = "kkterm.screenshotsEditorTool.v1";

function isEditorTool(value: string | null): value is EditorTool {
  return EDITOR_TOOL_IDS.includes(value as EditorTool);
}

/** The tool the editor opens with: the last one picked from its toolbar, else Arrow. */
export function readLastEditorTool(): EditorTool {
  try {
    const stored = localStorage.getItem(EDITOR_TOOL_STORAGE_KEY);
    return isEditorTool(stored) ? stored : DEFAULT_EDITOR_TOOL;
  } catch {
    return DEFAULT_EDITOR_TOOL;
  }
}

export function writeLastEditorTool(tool: EditorTool) {
  try {
    localStorage.setItem(EDITOR_TOOL_STORAGE_KEY, tool);
  } catch {
    // Module preferences are best-effort.
  }
}
