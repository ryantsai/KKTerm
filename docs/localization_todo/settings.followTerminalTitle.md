# settings.followTerminalTitle

- **English value**: `Terminal titles as tab names (OSC 0/2)`
- **Namespace**: `settings`
- **File/component**: `src/modules/settings/TerminalSettings.tsx`
- **UI role**: `label`
- **User flow**: Settings → Terminal → Terminal integrations toggle that lets programs name terminal Tabs with OSC 0/2 window titles.
- **Tone**: Concise setting label.
- **Placeholders**: none
- **Context/meaning**: "Terminal title" is the window title a program sets with the OSC 0/2 escape sequence (like a shell prompt or vim setting the window name), not a heading in the UI.
- **Domain notes**: Tab and Child Connection Tab are KKTerm Workspace terms. OSC 0/2 stays as-is. Off by default. Best-effort translations require an intentional review.
