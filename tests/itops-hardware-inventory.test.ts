import assert from "node:assert/strict";
import test from "node:test";
import { registerHooks } from "node:module";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ensureI18nReady, switchLanguage } from "../src/i18n/config";
import type { RackDeviceInventory, RackItemKind } from "../src/types";
import {
  isDeviceInventoryValid, localInventoryDate, normalizeDeviceInventory, rackInventorySections,
} from "../src/modules/itops/rackDeviceInventory";

const stylesheetHook = registerHooks({ load(url, context, nextLoad) {
  return url.endsWith(".css") ? { format: "module", source: "", shortCircuit: true } : nextLoad(url, context);
} });
const { RackInventoryFields } = await import("../src/modules/itops/RackInventoryFields");
stylesheetHook.deregister();
await ensureI18nReady();
await switchLanguage("en");

const service = { id: "service-1", date: "2024-02-29", notes: "Replaced disk in bay 3" };

test("inventory normalization preserves dated history and does not mutate an edit draft", () => {
  const draft: RackDeviceInventory = { cpu: " 2 × Xeon ", memory: " ", raid: " RAID 10 ",
    maintenance: [{ ...service, date: " 2024-02-29 ", notes: " Replaced disk in bay 3 " }] };
  const original = structuredClone(draft);
  assert.deepEqual(normalizeDeviceInventory(draft), {
    cpu: "2 × Xeon", raid: "RAID 10", maintenance: [service],
  });
  assert.deepEqual(draft, original);
  assert.equal(normalizeDeviceInventory({ cpu: " ", maintenance: [] }), null);
  assert.equal(isDeviceInventoryValid({}), true);
});

test("maintenance validation accepts real dates and rejects incomplete or duplicate entries", () => {
  assert.equal(isDeviceInventoryValid({ maintenance: [service] }), true);
  for (const date of ["2025-02-29", "2024-04-31", "2024-2-29", "0000-01-01", "", "tomorrow"]) {
    assert.equal(isDeviceInventoryValid({ maintenance: [{ ...service, date }] }), false, date);
  }
  for (const patch of [{ id: " " }, { id: "x".repeat(129) }, { notes: " " }, { notes: "x".repeat(2001) }]) {
    assert.equal(isDeviceInventoryValid({ maintenance: [{ ...service, ...patch }] }), false);
  }
  assert.equal(isDeviceInventoryValid({ maintenance: [service, { ...service }] }), false);
});

test("inventory limits protect persistence without truncating operator text", () => {
  assert.equal(isDeviceInventoryValid({ cpu: "界".repeat(500), maintenance: [{ ...service, notes: "界".repeat(2000) }] }), true);
  assert.equal(isDeviceInventoryValid({ network: "x".repeat(501) }), false);
  assert.equal(isDeviceInventoryValid({ powerSupply: "x".repeat(501) }), false);
  const maintenance = Array.from({ length: 100 }, (_, i) => ({ ...service, id: `entry-${i}` }));
  assert.equal(isDeviceInventoryValid({ maintenance }), true);
  assert.equal(isDeviceInventoryValid({ maintenance: [...maintenance, { ...service, id: "extra" }] }), false);
  assert.equal(normalizeDeviceInventory({ cpu: "x".repeat(501) })?.cpu?.length, 501);
  assert.equal(localInventoryDate(new Date(2026, 0, 2, 23, 59)), "2026-01-02");
});

function render(value: RackDeviceInventory, disabled = false, sections: { specs?: boolean; maintenance?: boolean } = {}) {
  return renderToStaticMarkup(createElement(RackInventoryFields, { value, onChange: () => {}, disabled, ...sections }));
}

test("every real device type keeps a service history; computer-like types also document specifications", () => {
  const specKinds: RackItemKind[] = ["server", "storage", "connection", "genericDevice"];
  const maintenanceOnly: RackItemKind[] = [
    "switch", "router", "firewall", "pdu", "ups", "kvm", "patchPanel", "cableManagement",
  ];
  for (const kind of specKinds) assert.deepEqual(rackInventorySections(kind, {}), { specs: true, maintenance: true }, kind);
  for (const kind of maintenanceOnly) assert.deepEqual(rackInventorySections(kind, {}), { specs: false, maintenance: true }, kind);
  assert.deepEqual(rackInventorySections("kuaiguai", {}), { specs: false, maintenance: false });
  // Saved data never disappears behind a type rule.
  assert.equal(rackInventorySections("ups", { powerSupply: "Hot-swap module" }).specs, true);
  assert.equal(rackInventorySections("ups", { powerSupply: " " }).specs, false);
  assert.equal(rackInventorySections("kuaiguai", { maintenance: [service] }).maintenance, true);
});

test("a maintenance-only device shows the service log without specification fields", () => {
  const markup = render({ maintenance: [service] }, false, { specs: false });
  assert.ok(markup.includes("Hardware maintenance"));
  assert.ok(markup.includes("Replaced disk in bay 3"));
  for (const text of ["Hardware specifications", "CPU", "Power supplies"]) assert.ok(!markup.includes(text), text);
  assert.match(markup, /data-tutorial-id="itops.rackInventory"/);
  assert.equal(render({}, false, { specs: false, maintenance: false }), "");
});

test("properties render every requested hardware specification and saved service entry", () => {
  const markup = render({ cpu: "2 × Xeon", memory: "256 GB ECC", storage: "8 × 2 TB SSD",
    network: "2 × 25 GbE", raid: "RAID 10", powerSupply: "2 × 750 W (1+1)", maintenance: [service] });
  for (const text of ["Hardware specifications", "CPU", "RAM", "Disks", "Network adapters", "RAID mode",
    "Power supplies", "2 × Xeon", "256 GB ECC", "8 × 2 TB SSD", "2 × 25 GbE", "RAID 10", "2 × 750 W (1+1)",
    "Hardware maintenance",
    "2024-02-29", "Replaced disk in bay 3", "Remove entry"]) assert.ok(markup.includes(text), text);
  assert.match(markup, /data-tutorial-id="itops.rackInventory"/);
  assert.match(markup, /type="date"/);
  assert.doesNotMatch(markup, /role="alert"/);
});

test("incomplete entries show inline validation and the entry limit disables adding", () => {
  assert.match(render({ maintenance: [{ ...service, notes: "" }] }), /role="alert"/);
  assert.doesNotMatch(render({}), /role="alert"/);
  const markup = render({ maintenance: Array.from({ length: 100 }, (_, i) => ({ ...service, id: `entry-${i}` })) });
  assert.match(markup, /<button[^>]*disabled=""[^>]*>Add entry<\/button>/);
  assert.match(render({ cpu: "Xeon" }, true), /<textarea[^>]*disabled=""/);
});
