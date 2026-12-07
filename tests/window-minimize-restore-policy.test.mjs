import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("main window minimize and restore route through native backend commands", async () => {
  const tauriLib = await readFile(
    new URL("../src/lib/tauri.ts", import.meta.url),
    "utf8",
  );
  const appTsx = await readFile(
    new URL("../src/App.tsx", import.meta.url),
    "utf8",
  );
  const mainToml = await readFile(
    new URL("../src-tauri/permissions/main.toml", import.meta.url),
    "utf8",
  );
  const libRs = await readFile(
    new URL("../src-tauri/src/lib.rs", import.meta.url),
    "utf8",
  );

  assert.match(
    tauriLib,
    /export async function minimizeMainWindow\(\)\s*\{[\s\S]*?invokeCommand\("minimize_main_window"\)/,
  );
  assert.match(
    tauriLib,
    /export async function restoreMainWindow\(\)\s*\{[\s\S]*?invokeCommand\("restore_main_window"\)/,
  );
  assert.doesNotMatch(tauriLib, /getCurrentWindow\(\)\.minimize\(/);
  assert.doesNotMatch(appTsx, /mainWindow\.unminimize\(/);
  assert.match(appTsx, /restoreMainWindow\(\)/);

  assert.match(mainToml, /"minimize_main_window"/);
  assert.match(mainToml, /"restore_main_window"/);
  assert.match(libRs, /minimize_main_window,/);
  assert.match(libRs, /restore_main_window,/);
});
