import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const read = (path) => readFile(new URL(`../${path}`, import.meta.url), "utf8");

const [appSource, startupSource, sidebarSource, typesSource, rustStorageSource, manualSource] =
  await Promise.all([
    read("src/App.tsx"),
    read("src/app/startupConnections.ts"),
    read("src/modules/workspace/connections/ConnectionSidebar.tsx"),
    read("src/types.ts"),
    read("src-tauri/src/storage.rs"),
    read("docs/manual/03-connections.md"),
  ]);

test("startup Connections are a General Settings list, not a Connection schema field", () => {
  assert.match(typesSource, /startupConnectionIds: string\[\];/);
  assert.match(
    rustStorageSource,
    /#\[serde\(default\)\]\s*startup_connection_ids: Vec<String>,/,
    "older settings JSON without the field must still load",
  );
  assert.match(
    rustStorageSource,
    /settings\.startup_connection_ids = unique_non_empty_strings\(settings\.startup_connection_ids\);/,
  );
  assert.doesNotMatch(rustStorageSource, /open_on_startup INTEGER/);
});

test("App opens startup Connections once per launch after General Settings load", () => {
  assert.match(appSource, /useStartupConnections\(generalSettingsReady\);/);
  assert.match(
    startupSource,
    /if \(!generalSettingsReady \|\| !isTauriRuntime\(\) \|\| startupConnectionsAlreadyOpened\(\)\)/,
  );
  assert.match(startupSource, /window\.sessionStorage\.setItem\(STARTUP_CONNECTIONS_OPENED_KEY, "1"\)/);
  assert.match(
    startupSource,
    /setActiveWorkspace\(entry\.workspaceId\);[\s\S]*openStartupConnection\(entry\);[\s\S]*setActiveWorkspace\(originalWorkspaceId\);/,
    "each Connection opens in its own Workspace, then the user's Workspace is restored",
  );
  assert.match(
    startupSource,
    /hideTopTabButtons[\s\S]*loadStoredChildConnections\(\)[\s\S]*openChildConnectionLayout\(connection, childConnections\)/,
    "Child Connection Tab mode reopens the saved child layout like an Activity Rail shortcut",
  );
});

test("Connection Tree menu toggles open-on-start with a Status Bar notice", () => {
  assert.match(
    sidebarSource,
    /t\(opensOnStartup \? "connections\.removeFromStartup" : "connections\.openOnStartup"\)/,
  );
  assert.match(sidebarSource, /invokeCommand\("update_general_settings", \{ request: nextSettings \}\)/);
  assert.match(sidebarSource, /"connections\.removedFromStartupStatus" : "connections\.addedToStartupStatus"/);
  assert.match(manualSource, /connections\.openOnStartup/);
});
