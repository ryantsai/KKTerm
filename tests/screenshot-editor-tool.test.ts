import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import {
  EDITOR_TOOL_IDS,
  readLastEditorTool,
  writeLastEditorTool,
} from "../src/modules/screenshots/editorTool";

function stubLocalStorage(t: test.TestContext, storage: Pick<Storage, "getItem" | "setItem">) {
  Object.defineProperty(globalThis, "localStorage", { configurable: true, value: storage });
  t.after(() => Reflect.deleteProperty(globalThis, "localStorage"));
}

function memoryStorage() {
  const values = new Map<string, string>();
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => {
      values.set(key, value);
    },
  };
}

test("editor opens with Arrow until a tool has been picked", (t) => {
  stubLocalStorage(t, memoryStorage());
  assert.equal(readLastEditorTool(), "arrow");
});

test("editor reopens with the last tool picked from its toolbar", (t) => {
  stubLocalStorage(t, memoryStorage());
  for (const tool of EDITOR_TOOL_IDS) {
    writeLastEditorTool(tool);
    assert.equal(readLastEditorTool(), tool);
  }
});

test("unknown stored tools and unavailable storage fall back to Arrow", (t) => {
  const storage = memoryStorage();
  stubLocalStorage(t, storage);
  storage.setItem("kkterm.screenshotsEditorTool.v1", "laser");
  assert.equal(readLastEditorTool(), "arrow");

  stubLocalStorage(t, {
    getItem: () => {
      throw new Error("storage unavailable");
    },
    setItem: () => {
      throw new Error("storage unavailable");
    },
  });
  assert.doesNotThrow(() => writeLastEditorTool("pencil"));
  assert.equal(readLastEditorTool(), "arrow");
});

test("editor initializes from and records the toolbar tool choice", async () => {
  const editor = await readFile(
    new URL("../src/modules/screenshots/ScreenshotEditor.tsx", import.meta.url),
    "utf8",
  );
  assert.match(editor, /useState<EditorTool>\(readLastEditorTool\)/);
  assert.match(editor, /setTool\(item\.id\);\s*writeLastEditorTool\(item\.id\);/);
});
