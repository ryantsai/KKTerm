// Opens the Connections marked "Open When KKTerm Starts"
// (`GeneralSettings.startupConnectionIds`) once per app launch. Paired with
// Start with Windows, this lets a Connection such as a WSL shell whose startup
// script runs autossh come up unattended. Each Connection opens inside its own
// Workspace; the Workspace Canvas stays mounted in the background, so the
// Sessions start even when another Module is showing.

import { useEffect } from "react";
import i18next from "../i18n/config";
import { invokeCommand, isTauriRuntime } from "../lib/tauri";
import { loadStoredChildConnections } from "../modules/workspace/connections/childConnections";
import { flattenConnections } from "../modules/workspace/connections/treeUtils";
import { DEFAULT_WORKSPACE_ID, useWorkspaceStore } from "../store";
import type { Connection } from "../types";

// Session-scoped so a WebView reload does not open the Connections again.
const STARTUP_CONNECTIONS_OPENED_KEY = "kkterm.startupConnectionsOpened";

type StartupConnection = { connection: Connection; workspaceId: string };

export function useStartupConnections(generalSettingsReady: boolean) {
  useEffect(() => {
    if (!generalSettingsReady || !isTauriRuntime() || startupConnectionsAlreadyOpened()) {
      return;
    }
    markStartupConnectionsOpened();
    void openStartupConnections().catch((error: unknown) => {
      const message = error instanceof Error ? error.message : String(error);
      useWorkspaceStore.getState().showStatusBarNotice(
        i18next.t("connections.startupConnectionsOpenError", { message }),
        { tone: "error" },
      );
    });
  }, [generalSettingsReady]);
}

async function openStartupConnections() {
  const startupIds = useWorkspaceStore.getState().generalSettings.startupConnectionIds;
  if (startupIds.length === 0) {
    return;
  }
  const wanted = new Set(startupIds);
  const found: StartupConnection[] = [];
  for (const workspace of await invokeCommand("list_workspaces")) {
    const tree = await invokeCommand("list_connection_tree", { workspaceId: workspace.id });
    for (const connection of flattenConnections(tree)) {
      if (wanted.has(connection.id)) {
        found.push({ connection, workspaceId: workspace.id });
      }
    }
  }
  // Open in the order the user marked them; deleted Connections are skipped.
  found.sort(
    (left, right) =>
      startupIds.indexOf(left.connection.id) - startupIds.indexOf(right.connection.id),
  );
  if (found.length === 0) {
    return;
  }

  const originalWorkspaceId = useWorkspaceStore.getState().activeWorkspaceId;
  for (const entry of found) {
    useWorkspaceStore.getState().setActiveWorkspace(entry.workspaceId);
    openStartupConnection(entry);
  }
  useWorkspaceStore.getState().setActiveWorkspace(originalWorkspaceId);
}

// Same open path as an Activity Rail shortcut: with Child Connection Tabs on,
// reopen the Connection's saved child layout instead of a fresh Tab.
function openStartupConnection({ connection, workspaceId }: StartupConnection) {
  const state = useWorkspaceStore.getState();
  if (state.generalSettings.hideTopTabButtons) {
    const childConnections = loadStoredChildConnections().filter(
      (child) =>
        child.parentConnectionId === connection.id &&
        (child.workspaceId ?? DEFAULT_WORKSPACE_ID) === workspaceId,
    );
    if (childConnections.length > 0) {
      state.openChildConnectionLayout(connection, childConnections);
      return;
    }
  }
  state.openConnection(connection);
}

function startupConnectionsAlreadyOpened() {
  try {
    return window.sessionStorage.getItem(STARTUP_CONNECTIONS_OPENED_KEY) === "1";
  } catch {
    return false;
  }
}

function markStartupConnectionsOpened() {
  try {
    window.sessionStorage.setItem(STARTUP_CONNECTIONS_OPENED_KEY, "1");
  } catch {
    // Without sessionStorage a reload may reopen them; opening still works.
  }
}
