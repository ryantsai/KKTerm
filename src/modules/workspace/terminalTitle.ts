// Display rules for program-set terminal titles (OSC 0/2). The title is
// runtime-only Pane state; it names a Tab, Pane, or Child Connection Tab only
// while Terminal Settings `followTerminalTitle` is on and the user has not
// pinned the name by renaming it by hand.

import type { TerminalPane, WorkspacePane, WorkspaceTab } from "../../types";

function isTerminalPane(pane: WorkspacePane): pane is TerminalPane {
  return pane.kind === undefined || pane.kind === "terminal";
}

/** The terminal title a Pane should show, or null when its stored name applies. */
export function followedTerminalTitle(
  pane: WorkspacePane | undefined,
  followTerminalTitle: boolean,
): string | null {
  if (!followTerminalTitle || !pane || !isTerminalPane(pane) || pane.titlePinned) {
    return null;
  }
  return pane.terminalTitle || null;
}

/** Tab Strip label: a manual rename wins, then the focused terminal Pane's
 * title, then the Tab's own title. */
export function tabDisplayTitle(tab: WorkspaceTab, followTerminalTitle: boolean): string {
  const manualTitle = tab.displayTitle?.trim();
  if (manualTitle) {
    return manualTitle;
  }
  const pane = tab.panes.find((entry) => entry.id === tab.focusedPaneId) ?? tab.panes[0];
  return followedTerminalTitle(pane, followTerminalTitle) ?? tab.title;
}
