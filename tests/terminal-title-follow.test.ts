import assert from "node:assert/strict";
import test from "node:test";
import { effectiveWorkspaceShortcutBindings, WORKSPACE_SHORTCUT_ACTIONS } from "../src/modules/workspace/keymap";
import { renameActiveTabDetail } from "../src/modules/workspace/renameActiveTab";
import { followedTerminalTitle, tabDisplayTitle } from "../src/modules/workspace/terminalTitle";
import type { Connection, TerminalPane, WorkspaceTab } from "../src/types";

const connection = {
  id: "conn-build",
  name: "build-server",
  host: "build",
  user: "ops",
  type: "ssh",
  status: "idle",
} as Connection;

function terminalPane(overrides: Partial<TerminalPane> = {}): TerminalPane {
  return {
    kind: "terminal",
    id: "pane-1",
    title: "build-server#5",
    toolbarTitle: "build-server#5",
    cwd: "~",
    buffer: "",
    connection,
    ...overrides,
  };
}

function tab(overrides: Partial<WorkspaceTab> = {}): WorkspaceTab {
  return {
    id: "tab-1",
    title: "build-server",
    subtitle: "",
    kind: "terminal",
    panes: [terminalPane()],
    connection,
    ...overrides,
  };
}

test("terminal titles name a Pane only while following is on and the name is not pinned", () => {
  const titled = terminalPane({ terminalTitle: "my-task" });
  assert.equal(followedTerminalTitle(titled, true), "my-task");
  assert.equal(followedTerminalTitle(titled, false), null, "setting off keeps stored names");
  assert.equal(
    followedTerminalTitle({ ...titled, titlePinned: true }, true),
    null,
    "a hand-renamed Child Connection Tab keeps its name",
  );
  assert.equal(followedTerminalTitle(terminalPane(), true), null, "no title yet falls back");
  assert.equal(followedTerminalTitle(undefined, true), null);
});

test("Tab Strip label prefers a manual rename, then the focused Pane's terminal title", () => {
  const panes = [
    terminalPane({ id: "pane-1", terminalTitle: "vim notes.md" }),
    terminalPane({ id: "pane-2", terminalTitle: "claude: fix login" }),
  ];
  assert.equal(tabDisplayTitle(tab({ panes, focusedPaneId: "pane-2" }), true), "claude: fix login");
  assert.equal(tabDisplayTitle(tab({ panes }), true), "vim notes.md", "first Pane when none is focused");
  assert.equal(tabDisplayTitle(tab({ panes }), false), "build-server");
  assert.equal(
    tabDisplayTitle(tab({ panes, displayTitle: "deploy" }), true),
    "deploy",
    "a Tab renamed by hand stays fixed",
  );
  assert.equal(tabDisplayTitle(tab({ panes, displayTitle: null }), true), "vim notes.md");
});

test("rename-current-Tab shortcut ships unbound and targets the visible name", () => {
  const action = WORKSPACE_SHORTCUT_ACTIONS.find((entry) => entry.id === "renameTab");
  assert.equal(action?.scope, "workspace");
  assert.equal(action?.defaultBinding, null);
  assert.equal(effectiveWorkspaceShortcutBindings({}).get("renameTab"), null);

  const childGroup = tab({
    childConnectionGroupParentId: connection.id,
    focusedPaneId: "pane-a",
    maximizedPaneId: "pane-b",
    panes: [
      terminalPane({ id: "pane-a", childConnectionId: "child-a" }),
      terminalPane({ id: "pane-b", childConnectionId: "child-b" }),
    ],
  });
  assert.deepEqual(
    renameActiveTabDetail({ activeTabId: "tab-1", hideTopTabButtons: true, tabs: [childGroup] }),
    { tabId: "tab-1", childConnectionId: "child-b" },
    "the maximized Child Connection Tab is the one on screen",
  );
  assert.deepEqual(
    renameActiveTabDetail({ activeTabId: "tab-1", hideTopTabButtons: false, tabs: [childGroup] }),
    { tabId: "tab-1" },
    "with the Tab Strip visible the Tab itself is renamed",
  );
  assert.deepEqual(
    renameActiveTabDetail({ activeTabId: "tab-1", hideTopTabButtons: true, tabs: [tab()] }),
    { tabId: "tab-1" },
  );
  assert.equal(renameActiveTabDetail({ activeTabId: "missing", hideTopTabButtons: false, tabs: [tab()] }), null);
});
