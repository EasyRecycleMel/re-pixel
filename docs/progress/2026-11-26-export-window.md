# 2026-11-26 — Export choices in a window

The owner asked for the export choices to leave the settings column and appear only when Export is pressed.

## Changed

- **The Export section is gone from the settings column** (format, quality, suffix, folder, the save-each-result
  box). The column ends with Faces and Image Info; Export stays pinned at its foot.
- **Export opens the export window** (the framework's `Dialog`), titled "Export 1 image" / "Export N images": the
  format (PNG or JPEG, with the quality for JPEG), the name suffix with the name the shown image's result takes, the
  folder (beside each original, or one chosen with Choose Folder…; Save Beside Originals goes back), then Export or
  Cancel. The choices are a copy of the export settings: Export saves them and exports the selection with them;
  Cancel keeps nothing. A folder picked while the window is open goes into the window.
- The menu item and Cmd+E are now "Export…" and open the same window.
- "Save each result when it is done" stays in Preferences (Export page): it is about later enhancements, not this
  export, and the window only opens once there is a result to export.

## Tests

A window test: the settings column has no format choice; Export opens the window; JPEG then Cancel keeps PNG and
writes nothing; JPEG then Export keeps JPEG and writes the result as a JPEG. The split-and-export test exports through
the window; the Enhance All save test sets the save setting in the stored settings.

## Not done

- The window itself was not seen in a capture: macOS refused the keystrokes that would open it in the real app.
  The settings column without the section was checked in a capture.
