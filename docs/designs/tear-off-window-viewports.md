# Detached document workspaces

On desktop, drag a PDF tab out of its strip to open a full PdfCraft workspace. A detached workspace uses the same menus, toolbars, document tools, and Assistant controls as the primary window. The macOS menu bar acts on the focused window. Each window remembers whether its Assistant panel is open, and the shared assistant follows focus.

A tab keeps its live document, position, and undo history when it moves. Each workspace owns its tabs, panels, and dialogs. Use **Window ▸ Merge all windows** to bring tabs back into the main window. Closing a secondary window asks about its unsaved documents. Quitting asks about unsaved documents in every window.

The browser keeps one window. On Wayland, use the tab's context menu to move it to another window. The control channel targets the focused workspace for commands and the primary workspace for synthetic widget input.

This builds on [the upstream workspace implementation](https://github.com/storytold/pdfcraft/pull/3483) and integrates the assistant's panel, document context, and edit refresh. The earlier local trial used a simplified viewer and was rejected because it lacked the standard workspace and assistant.

| State | Acceptance |
| --- | --- |
| Verified | The one-job macOS build passed. Staged and installed runs each detached a synthetic PDF into a second OS window, compared the native menu headings and items across both windows, and found only the expected difference in the Window menu's document list, and opened Assistant and Document Properties using those menus while the detached PDF was active. A second run using the installed shared Assistant component confirmed the helper reported ready with the detached PDF active. Window capture was unavailable. No model request was sent. |
| Verified | Formatting, layer, asset, and parity checks passed. The one-job app, engine, and UI test run completed with 3,357 passing tests and nine ignored. Strict Clippy passed for the three affected crates, and the WebAssembly check passed for all 33 target crates. |
| Deployed | Replaced the local Mac’s trial bundle and reopened the normal assistant-enabled PdfCraft after installed-path verification. The previous signed app and validated rollback ZIP were retained. |
