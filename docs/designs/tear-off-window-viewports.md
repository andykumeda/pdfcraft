# Detached document workspaces

On desktop, drag a PDF tab out of its strip to open a full PdfCraft workspace. A detached workspace uses the same menus, toolbars, document tools, and Assistant controls as the primary window. The macOS menu bar acts on the focused window. Each window remembers whether its Assistant panel is open, and the shared assistant follows focus.

A tab keeps its live document, position, and undo history when it moves. Each workspace owns its tabs, panels, and dialogs. Use **Window ▸ Merge all windows** to bring tabs back into the main window. Closing a window asks about unsaved documents in that window and leaves the others open. Quitting asks about unsaved documents in every window.

The browser keeps one window. On Wayland, use the tab's context menu to move it to another window. The control channel targets the focused workspace for commands and the primary workspace for synthetic widget input.

This builds on [the upstream workspace implementation](https://github.com/storytold/pdfcraft/pull/3483) and integrates the assistant's panel, document context, and edit refresh. The earlier local trial used a simplified viewer and was rejected because it lacked the standard workspace and assistant.

| State | Acceptance |
| --- | --- |
| Verified | The one-job macOS build passed. Staged and installed runs each detached a synthetic PDF into a second OS window, compared the native menu headings and items across both windows, and found only the expected difference in the Window menu's document list, and opened Assistant and Document Properties using those menus while the detached PDF was active. A second run using the installed shared Assistant component confirmed the helper reported ready with the detached PDF active. Window capture was unavailable. No model request was sent. |
| Verified | Formatting, layer, asset, and parity checks passed. The one-job app, engine, and UI test run completed with 3,357 passing tests and nine ignored. Strict Clippy passed for the three affected crates, and the WebAssembly check passed for all 33 target crates. |
| Deployed | Replaced the local Mac’s trial bundle and reopened the normal assistant-enabled PdfCraft after installed-path verification. The previous signed app and validated rollback ZIP were retained. |


## File opening and window closing

Desktop PdfCraft enables **Open files in new windows** by default. Change it under **Preferences ▸ Documents and view**. The first file can use an empty workspace. Opening an already open PDF brings its window forward. To change the preference through the opt-in control channel, set `open-files-in-new-windows` to `true` or `false`.

The original window can close while detached windows stay open. Its native host is hidden because the app's other windows depend on it. It returns as Home when the last detached window closes. **Quit PdfCraft** still checks all open windows for unsaved work.

| Workstream | State | Acceptance |
| --- | --- | --- |
| File opening | Verified | Both staged and installed native macOS runs found the preference in Settings, opened a second PDF in a separate OS window by default, and opened a tab after disabling the preference. |
| Window closing | Verified | Both native runs closed the original and a detached workspace through their window close buttons. In each case, the same other OS window and its PDF stayed open. Native Quit then exited normally. |
| Regression checks | Verified | The one-job native build, formatting, layering, assets, parity, strict Clippy and the 33-crate WebAssembly check passed. Across reruns, 2,727 scoped app and UI tests passed and five were ignored. The full run flagged a Quit-menu test expectation and timed out in a navigation control test. The corrected UI unit suite and the isolated navigation retry passed. |
| Local installation | Deployed | Installed the verified candidate on this Mac and retained the previous signed application for rollback. |
