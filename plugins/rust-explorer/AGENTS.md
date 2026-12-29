# rust-explorer

The file manager, Recycle Bin and desktop. `main.rs` wires modules, re-exports shared state and runs `main()`; `state.rs` holds shared types/TLS state, `wndproc/` holds the main window procedure, `wall.rs` paints desktop wallpaper, `main_helpers.rs` holds startup/fullscreen helpers, and `main_tests.rs` holds tests. Test with `scripts\check.ps1 -p rust-explorer`; look at it with `scripts\shot-window.ps1 rust-explorer out.png C:\Windows`.

| Path under `src/` | What |
|---|---|
| `actions/` | open, new, rename, paste (`pasted.rs`: select what came), properties and ZIP handling (`mod.rs`, submodules; `as_admin.rs` = a new item where only an administrator may write; `opening.rs` = what Enter and a double click open). |
| `appchooser/` | the "Choose an app" window of "Open with…" (#667): search field, handlers + Start menu programs, "Browse…" last. |
| `ask_delete.rs` | the question before files go to the Recycle Bin (#1931) and Shift+Delete permanent delete confirmation default (#4160). |
| `batch_rename/` | Rename (F2, toolbar, menus): the name box on one item, a window for several (`mod.rs`, `dialog.rs`; pure: `layout.rs` where its parts are, `plan.rs` new names and conflicts, `steps.rs` order and swaps). |
| `checksum.rs` | "SHA-256 checksum" of one file: progress, result and the comparison with the checksum on the clipboard, in one task dialog on its own thread. |
| `clipcue.rs` | the cue on files waiting on the clipboard (#681): cut = dimmed icon, copy = outline. |
| `desk/` | desktop icon layout, drag-and-drop and Wallpaper Engine host; `grid.rs` is the icon grid: each monitor's part with its own cell size, and which cell an icon gets (pure, tested). |
| `desk_alpha/` | Unified Windows 11-style 32-bit ARGB desktop compositor (`mod.rs`, `font.rs`, `label.rs`, `render.rs`, `input.rs`, `hit.rs`). |
| `desk_arrow.rs` | Shortcut arrow overlay (`imageres.dll` icon 163 / Windows `Shell Icons` value 29), visibility toggle (`no-shortcut-arrows`), and cross-window live broadcast (#3778, #3949). |
| `desk_icons.rs` | High-DPI desktop shell icon extraction (SHIL_LARGE / EXTRALARGE / JUMBO with GDI+ bicubic scaling) and translucent drag ghost bitmaps. |
| `desk_metrics.rs` | Desktop icon metrics: the icon size, the grid cell and the label font, in DIP. |
| `desktop/` | the desktop: icon options and its background menu. |
| `details/` | the details pane on the right of the list (`mod.rs`, `snapshot.rs`, `layout.rs`, `paint.rs`, `window.rs`). |
| `edits.rs` | the subclassed edit boxes. |
| `exact.rs` | std::fs for files whose name an ordinary path cannot say (`foo.`, `nul`): file jobs use it as `fs`; a row's file is `row_path`, never `dir.join(name)`. |
| `explorer_pins.rs` | Windows Explorer's pinned Quick access folders, read from its `.automaticDestinations-ms` Jump List (`DestList` stream) so a first run can import them (#1109). |
| `fences/` | Desktop fences: persistence and lifecycle, selection, layout/drag mechanics, mirrored folders, painting/text, menus and rename, window procedure and OLE drops (split from `fences.rs`). |
| `finding/` | search, folder sizes, network drives and the pane's "Recent files" (`mod.rs`, `gone.rs`, `indexed.rs` = answers of the rust-search service, on workers, `net.rs`, `lan.rs` = the computers of the Network page, `recent.rs`, `scope.rs`, `local.rs`, `sizes.rs`). |
| `folders.rs` | what is remembered about each folder: its sort order, its view (a folder without one takes that of the nearest folder above) and how often it is opened (`folders.txt`). |
| `handlers/` | the big arms of the window procedure. |
| `icons_only.rs` | "Always show icons, never thumbnails" (#2856): Windows `IconsOnly` setting and `DisableThumbnails` policy, live sync across windows and desktop. |
| `jobs/` | Background file jobs (`mod.rs`, `walk.rs`, `volume.rs`, `copy.rs`, `delete.rs`, `archive.rs`, `tar_rar.rs`). |
| `jump_list.rs` | the pinned folders in the taskbar's Jump List (#3238): written at window start and after each change of the pins, on a thread of its own. |
| `labels.rs` | colour labels of folders (#2191): the file, the menu, the "Favorites" of the left pane. |
| `layouts/` | desktop icon history, manual checkpoints and undo restore. |
| `listing/` | reading a folder into rows, sorting and grouping them; `reader.rs` reads away from the UI thread (`start` = the window's first folder, `front` = the tab left in front after one closed, both with an empty "Loading…" list if it takes long; `go`, `go_tab`, `reload`; work that needs the new rows goes into `go_then`/`reload_then`), `refresh.rs` is the 1.5 s poll, takes changed files in place and leaves a folder deleted elsewhere for its nearest parent, `load` reads at once, `relist` lays out the rows already read; `icon_groups.rs` fills the grouped icon view by differences, `pictures/` (`mod.rs`, `cache.rs`, `imagelist.rs`, `inbox.rs`) drains thumbnails within a 128 MB native backing cap and caches warm/negative results across reloads. Warm pictures have a separate 48 MiB / 2700-picture limit, with less visited folders evicted first. |
| `main.rs` | module declarations, re-exports and `fn main()`. |
| `main_helpers.rs` | `namespace_target`, `bin_wanted`, `focus_is_text_input`, `toggle_fullscreen`. |
| `main_tests.rs` | unit tests moved out of `main.rs`. |
| `menu/` | WinRust menu drawing on top of native, keyboard-accessible popup menus. |
| `menus/` | the context menus and "open terminal here". |
| `navigate/` | going to folders, the address bar, tabs, views and drive names (`mod.rs`, `view.rs`, `zoom.rs` = frame-paced Ctrl+wheel zoom, `tabs.rs`, `scrolls.rs`, `targets.rs` = names of the places and what is above each, `names.rs` = the text of a row, on Home the left pane's name of a known folder; only a text, files go by the row's own name, `typed.rs` makes a full path of what is typed there (`..`, `Sub`, `shell:startup`), `ejected.rs` closes the tabs of an ejected drive). |
| `newfile/` | "New" submenu: registry ShellNew file types with their icons, plus "Shortcut…" (`shortcut.rs`, #1888) and "New file type…". |
| `notice/` | the card at the bottom of the window that tells what was done or what failed, with Undo (`rules.rs`: texts, times and places, pure; `window.rs`: the card itself). |
| `openwith.rs` | "Open with…" (#667): Windows' picker when Explorer is the shell, else our own list of the file type's programs (`IAssocHandler`) and "Choose another app…". |
| `ownstyle.rs` | the file manager's own theme (#1426, "Theme" in the View menu): as the bar, as Windows' app mode, or a fixed style. |
| `look_menu.rs` | "Appearance", "Window buttons" and "Window opacity" in the View menu; `ui/skin.rs` holds what the looks (macOS, Deepin, GNOME, Windows) differ in: colours, corners, the full-height left pane. Unit tests see the Windows look unless they set `skin::TRY`. |
| `ui/told.rs` | what a screen reader is told about the drawn strip on top and the left pane (`common::a11y`); the file list is Windows' own control. |
| `pins.rs` | Rust Explorer's ordered Quick access list, independent of the Windows Shell's pins. |
| `places.rs` | wallpaper, the saved window place and where the desktop icons may go. |
| `power.rs` | The shut-down box behind Alt+F4 on the desktop (#189). |
| `quicklook/` | Space shows the selected file large without a program (`kind.rs` what as, `load.rs` reader thread, `pdf.rs` Windows.Data.Pdf, `film.rs` mfplay.dll, `window.rs`, `paint.rs`). The window never takes the keyboard, so the list keeps the arrows and it follows the selection. Files are read into memory and let go of; a film is not, so `activate` and `delete_in_background` close it. Cloud-only files are not fetched. |
| `tags.rs` | Colour tags of files (`%APPDATA%\WinRust\file-tags.txt`), a dot next to the name and a list per colour in the left pane. Folders keep their labels (`labels.rs`). `undo::record` and the undo runs call `tags::moved`, so a rename or move takes the tag along. A list of our own (`ui::shelf()`: recent files, a colour) is shown like search hits but is no search. |
| `twin/` | The second pane (F8, View menu): its own folder, rows, way back and list window, because `ST` holds one list. `mod.rs` state and reading, `window.rs` messages, `paint.rs` header and rows, `keys.rs`, `menu.rs` (also "Copy / Move to the other pane" of the first pane's menu). `layout_nav_and_list` gives it half of the lists' room. Shown archives, phones and our own pages stay with the first pane (`can_show`). |
| `preview.rs` | A bigger picture next to the pointer while it rests on a picture or a video (#139). A cloud-only file shows the picture the cloud has of it and is not downloaded. |
| `progress/` | Windows 11 style file-operation progress dialog and `panel.rs`. |
| `recycle/` | rust-explorer --bin: the Recycle Bin window (reads `$Recycle.Bin\<SID>\$I*`; `follow.rs`: the open window follows the bin). |
| `rowicons/` | the icons of the file list (`mod.rs`, `queue.rs`): extension and per-file icons read on background threads and drained in coalesced UI slices, the row drawn last first. |
| `sh/` | Shell COM integration: file ops, portable/MTP, clipboard/thumbs, context menu, drag-and-drop (`mod.rs`, `portable.rs`, `fileop.rs`, `rename_sink.rs`, `clip.rs`, `later.rs` = pictures Windows is still making (OneDrive), `menu_util.rs`, `menu.rs`, `bg_menu.rs`, `drop_util.rs`, `drop.rs`, `tab_drop.rs`). |
| `selmenu.rs` | "Select" in the folder's menu: all, none, invert. |
| `share/` | The Share submenu: the Windows share dialog, the share window of the program that syncs the files (`cloud.rs`), apps, `share.txt`. |
| `shellwin.rs` | Makes the file manager findable as a shell window (`SHOpenFolderAndSelectItems`). |
| `slideshow.rs` | Windows' desktop slideshow (`slideshow.ini`, `Desktop Slideshow` key), moved on by a background thread while Explorer is not the shell (#1934). |
| `startup.rs` | the command line and handing a folder to an open window (`--find`: with the search box ready). |
| `state.rs` | shared types (`Row`, `Hist`, `Tab`, `State`), constants (`MENU_*`, `BIN`) and TLS state. |
| `thumbicons/` | asynchronous, cached placeholder icons for the thumbnail and grouped icon views (`mod.rs`, `cache.rs`, `queue.rs`: extracts high-DPI shell icons off the UI thread and installs them in paced UI slices). |
| `thumbq.rs` | which picture of a folder is made next: on-screen rows first, those more than a screenful away wait (pure, tested). |
| `ui/` | window look and controls (`mod.rs`, `caption.rs` = the caption buttons, `usable.rs` = which toolbar commands can be used now, `dialog_dpi.rs` = a dialog at the scale of its own monitor, `frame.rs`, `thumb_rename.rs`, `label_fit.rs` = the name under a picture in lines, cut in its middle, `icon_tiles.rs` = the items of the icon views: card, picture, name and keyboard frame (Windows 98 leaves them to the list), `list_draw.rs`, `overlays/` (`mod.rs`, `checks.rs`: shortcut arrows and item check boxes (#2759)), `groups.rs`, `columns.rs`, `column_drag.rs`, `fitted.rs` = the columns next to the names (off by default), `marquee.rs`, `list_proc.rs`, `tab_bar.rs`, `layout.rs`, `paint.rs`, `status.rs`, `tips.rs`, `chrome.rs`, `nav_pins.rs`, `drives.rs`, `nav_sections.rs` = the three folding sections of the left pane, `nav_sections/save.rs` = the row that saves the `\\server` place on screen, `drive_tiles.rs`, `nav_layout.rs`, `nav_bar.rs` = the scrollbar of the left pane, `nav_paint.rs`, `nav_icons.rs` = the pane's coloured icons (off by default), `tests.rs`). |
| `undo/` | Ctrl+Z / Ctrl+Y undo and redo of file operations; `menu.rs` = their rows in the folder's menu. |
| `viewmode.rs` | the named views (extra large, large, medium, small icons, details) and their menu. |
| `wall.rs` | desktop wallpaper painting. |
| `wndproc/` | main window procedure (`mod.rs`, `events.rs`). |
| `zipx/` | Our own ZIP engine (`mod.rs`, `huffman.rs`, `deflate.rs`, `inflate.rs`, `write.rs`, `read.rs`, `names.rs`). |

`picker/src/` holds the file-only Open dialog: `lib.rs` (public API, `View`, `run`, `open`), `window.rs` (window procedure, layout, controls, navigation, shortcuts), `listing.rs`, `paint.rs` and `main.rs`.
