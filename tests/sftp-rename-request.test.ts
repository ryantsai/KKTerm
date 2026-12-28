import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import { createRenameRequestGate } from "../src/modules/workspace/connections/sftp/renameRequest.ts";

// Regression (#833): the parent never clears renameRequest and the pane
// effect consuming it re-runs on every parent re-render (the rename handler
// prop is a fresh identity each render). Each re-run reset the rename draft
// to the original filename, so typing in the rename box did nothing on both
// panes. The gate makes each request start an edit exactly once. A
// component-level test is not feasible in this harness (no DOM renderer),
// so the guard logic is tested directly plus a source check that the pane
// actually consults it before resetting the draft.

test("a rename request is consumed once across effect re-runs", () => {
  const gate = createRenameRequestGate();

  assert.equal(gate.isHandled(1_700_000_000_000), false);
  gate.markHandled(1_700_000_000_000);

  // Simulated parent re-renders with fresh handler identities: the same
  // request must not start (or reset) the edit again.
  for (let rerender = 0; rerender < 5; rerender += 1) {
    assert.equal(gate.isHandled(1_700_000_000_000), true);
  }
});

test("a later rename request with a new id is handled again", () => {
  const gate = createRenameRequestGate();
  gate.markHandled(1_700_000_000_000);

  assert.equal(gate.isHandled(1_700_000_060_000), false);
  gate.markHandled(1_700_000_060_000);
  assert.equal(gate.isHandled(1_700_000_060_000), true);
});

test("the file pane checks the gate before resetting the rename draft", async () => {
  const source = await readFile(
    new URL(
      "../src/modules/workspace/connections/sftp/SftpFilePane.tsx",
      import.meta.url,
    ),
    "utf8",
  );

  const gateCheck = source.indexOf("renameRequestGateRef.current.isHandled");
  const draftReset = source.indexOf("setRenameDraft(requestedFile.name)");
  assert.notEqual(gateCheck, -1, "pane should consult the rename request gate");
  assert.notEqual(draftReset, -1, "pane should still seed the draft from the file name");
  assert.ok(
    gateCheck < draftReset,
    "gate check must run before the draft is reset",
  );
  assert.match(
    source,
    /renameRequestGateRef\.current\.markHandled\(renameRequest\.requestId\)/,
    "pane should mark the request handled when the edit starts",
  );
});
