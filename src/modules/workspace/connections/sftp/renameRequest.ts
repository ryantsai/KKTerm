/**
 * One-shot gate for inline-rename requests from the context menu.
 *
 * The parent keeps the latest rename request in state and never clears it,
 * and the pane effect that consumes it re-runs whenever the parent
 * re-renders (its rename handler prop is a fresh function identity each
 * render). Without this gate every re-run re-selects the file and resets
 * the rename draft to the original name, so typing in the rename box
 * appears to do nothing. Each requestId may start an edit only once; a
 * later rename of the same file carries a new requestId.
 */
export function createRenameRequestGate() {
  let handledRequestId: number | null = null;
  return {
    isHandled(requestId: number) {
      return handledRequestId === requestId;
    },
    markHandled(requestId: number) {
      handledRequestId = requestId;
    },
  };
}

export type RenameRequestGate = ReturnType<typeof createRenameRequestGate>;
