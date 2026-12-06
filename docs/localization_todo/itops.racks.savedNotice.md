# itops.racks.savedNotice

- **English value**: `Saved device “{{name}}”.`
- **Namespace**: `itops`
- **File/component**: `src/modules/itops/RackItemDialog.tsx`
- **UI role**: `status bar success notice`
- **User flow**: The user saves an existing Rack Device in the Edit device dialog; the dialog stays open and this notice confirms the save.
- **Tone**: Concise, neutral confirmation.
- **Placeholders**: `{{name}}` — the Rack Device label, or its Rack Device Type name when the label is empty.
- **Context/meaning**: "Device" means a Rack Device (hardware mounted in an IT Ops Rack), matching the `itops.racks.editItemTitle` wording; it is not a Connection, Host, or OS device.
- **Domain notes**: zh-TW uses 儲存 and 裝置. Best-effort translations require an intentional review.
