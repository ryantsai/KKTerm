// The rename-current-Tab Workspace shortcut. Whichever surface shows the
// active Tab's name starts its own inline rename: the Tab Strip for ordinary
// Tabs, or the Connection Tree row when the focused Pane belongs to a Child
// Connection Tab (top Tab Strip hidden).

import type { WorkspaceTab } from "../../types";

export const RENAME_ACTIVE_TAB_EVENT = "kkterm:rename-active-tab";

export type RenameActiveTabDetail = {
  tabId: string;
  childConnectionId?: string;
};

export function renameActiveTabDetail(state: {
  activeTabId: string;
  hideTopTabButtons: boolean;
  tabs: readonly WorkspaceTab[];
}): RenameActiveTabDetail | null {
  const tab = state.tabs.find((entry) => entry.id === state.activeTabId);
  if (!tab) {
    return null;
  }
  if (!state.hideTopTabButtons) {
    return { tabId: tab.id };
  }
  const paneId = tab.maximizedPaneId ?? tab.focusedPaneId;
  const pane = tab.panes.find((entry) => entry.id === paneId) ?? tab.panes[0];
  const childConnectionId = pane?.childConnectionId ?? tab.childConnectionId;
  return childConnectionId ? { tabId: tab.id, childConnectionId } : { tabId: tab.id };
}

export function dispatchRenameActiveTab(state: {
  activeTabId: string;
  generalSettings: { hideTopTabButtons: boolean };
  tabs: readonly WorkspaceTab[];
}) {
  const detail = renameActiveTabDetail({
    activeTabId: state.activeTabId,
    hideTopTabButtons: state.generalSettings.hideTopTabButtons,
    tabs: state.tabs,
  });
  if (!detail) {
    return;
  }
  window.dispatchEvent(
    new CustomEvent<RenameActiveTabDetail>(RENAME_ACTIVE_TAB_EVENT, { detail }),
  );
}
