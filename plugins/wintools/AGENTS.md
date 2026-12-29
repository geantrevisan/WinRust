# wintools

One exe (`wintools.exe`) that holds Notepad, Calculator, Registry Editor, Event Viewer, Device Manager, Disk Management, the media
player and the notification card; the first argument picks the tool (`wintools <notepad|calc|regedit|events|devices|disks|player|notify> [args]`).
The installer also registers it as the stand-in for the Windows programs through IFEO (`redirect.rs`; `mmc.exe` only for
eventvwr/devmgmt/diskmgmt.msc, the rest passes through).
Test with `scripts\check.ps1 -p wintools`.

Disk and registry tools change a real system: `disks/` formats and deletes partitions, `regedit/` and `regperm.rs` write the
registry. Do not run those paths to try a change; test pure logic only. Every registry delete is backed up to a `.reg` first: keep that.

| File under `src/` | What |
|---|---|
| `main.rs` | argument dispatch; tool order = icon resource ids in `app.rc` |
| `gui/` | the Win32 wrappers every tool uses: window, controls (`controls.rs`), dialogs (`dialogs.rs`) |
| `theme/`, `anim.rs`, `draw.rs`, `gdip.rs`, `look_order.rs` | painting in the style from `common::style`, or as Windows' apps when `tools-style.txt` says so (`theme/mod.rs`, `theme/paint.rs`: buttons, menus, column titles; `theme/frame.rs`: the rounded panel around a field, list or tree, and its hint while it is empty; `theme/rows.rs`: rows of lists and trees, the sign before a row; `theme/bars.rs`: thin scroll bars over Windows' own; `theme/combo.rs`: drop-down lists); motion; hand-painted surfaces; smooth shapes through GDI+; RichEdit look order |
| `notepad/`, `richedit.rs` | tabbed RichEdit editor (`mod.rs`, `actions.rs`, `closed.rs`: reopening closed tabs, `codec.rs`, `conflict.rs`, `context.rs`, `face.rs`, `format.rs`: encoding and line ends, `moves.rs`, `place.rs`, `state.rs`, `tabs.rs`, `wrap.rs`) and the declarations `windows-sys` lacks |
| `calc/` | standard, scientific, programmer, converter (`mod.rs`, `eval.rs`, `faces.rs`: what the buttons show, `history.rs`: the list of results and its menu, `keys.rs`: what the buttons type, `last.rs`: the mode of the last time, `num.rs`: whole numbers kept exact, `ui.rs`, `units.rs`: most of the converter's units) |
| `regedit/`, `regsearch.rs`, `regperm.rs` | registry editor (`mod.rs`, `ops.rs`, `value.rs`, `multi.rs`, `order.rs`: sorting by a column, `address.rs`: the path field, `context.rs`: the right-click menu, `last.rs`: the key of the last time, `split.rs`: the line between keys and values, `refresh.rs`: F5), search, permissions |
| `events.rs`, `events/copy.rs`, `events/message.rs`, `events/rows.rs`, `events/saved.rs` | event log viewer, an event on the clipboard and the right-click menu, the publisher's text of an event, what a row shows and sorting by a column, saved logs and exporting one |
| `devices.rs`, `devices/class_icons.rs` | device manager; the icons of the device classes, from SetupAPI |
| `disks/` | disks and partitions: the list and the map (`mod.rs`, `map.rs`), what changes them (`ops.rs`) |
| `player/` | audio and video through Media Foundation (MFPlay): `mod.rs`, `delete.rs`, `icons.rs`, `layout.rs`, `media.rs`, `paint.rs`, `playlist.rs`, `state.rs`, `wndproc.rs` |
| `notify/` | `notify <title> <text> [--open <file or link>]` card and history (`mod.rs`, `centre.rs`, `history.rs`, `toast.rs`) |
| `redirect.rs` | standing in for Windows programs (IFEO) |

A face that differs from the text of a button goes through `gui::set_face`: the window text stays what screen readers say. In Windows 98
(`theme::classic()`) the native borders, rows and scroll bars stay.
