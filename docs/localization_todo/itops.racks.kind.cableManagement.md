# itops.racks.kind.cableManagement

- **English value**: `Cable management`
- **Namespace**: `itops`
- **File/component**: `src/modules/itops/RackItemDialog.tsx` (`RACK_ITEM_KINDS`), rendered through `itops.racks.kind.*` in `SitesTab.tsx`, `RackElevation.tsx`, and `RackStage.tsx`
- **UI role**: `Rack Device Type name` — object-picker card label/tooltip, dialog title chip, and the default faceplate label when a device has no custom label
- **User flow**: The user picks Cable management from the Rack View object picker to place a horizontal cable manager (finger duct) in a Rack, or sees it as the name of an unlabeled cable manager in the Rack elevation and callouts.
- **Tone**: Short noun phrase, same style as the sibling Rack Device Type names (`itops.racks.kind.patchPanel`, `itops.racks.kind.pdu`).
- **Placeholders**: none
- **Context/meaning**: The passive rack-mounted hardware that routes and organizes cables (a horizontal cable manager / finger duct), not the activity of managing cables and not a software feature. Prefer the local name for the physical rack accessory.
- **Domain notes**: zh-TW uses Taiwan IT hardware terminology (理線架); do not derive it from zh-CN. Best-effort translations require an intentional review.
