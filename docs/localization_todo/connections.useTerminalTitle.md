# connections.useTerminalTitle

- **English value**: `Follow Terminal Title`
- **Namespace**: `connections`
- **File/component**: `src/modules/workspace/connections/ConnectionSidebar.tsx`
- **UI role**: `button`
- **User flow**: Right-click menu item on a renamed Child Connection Tab or Tab that drops the manual name so it follows the program-set terminal title again. Shown only while Settings → Terminal → terminal titles as tab names is on.
- **Tone**: Title-case menu command.
- **Placeholders**: none
- **Context/meaning**: Resume following the OSC 0/2 window title set by the program running in the terminal. zh locales use "resume following" wording because the item only appears after a manual rename.
- **Domain notes**: Terminal title is the OSC 0/2 window title, not a UI heading. Best-effort translations require an intentional review.
