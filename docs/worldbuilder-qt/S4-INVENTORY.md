# S4 inventory and platform layer API

Step S4 of `PLAN.md`. Counts are from the tree after `sh patches/apply.sh` (0138 and 0142 applied), directory
`engine/GeneralsMD/Code/Tools/WorldBuilder/{src,include}`. Brief: `briefs/S4.md`.

## 1. Inventory (M1)

### Profile (settings) calls

`AfxGetApp()->GetProfile*/WriteProfile*` and the `CWinApp` members used directly: **256 call sites in 29 files**
(the plan's 152 predates the 0138 import, which added the `WBQt*Bridge.cpp` files).

| Kind | Sites |
|---|---|
| `GetProfileInt` | 114 |
| `WriteProfileInt` | 128 |
| `GetProfileString` | 6 |
| `WriteProfileString` | 8 (two pass `NULL, NULL`: delete a whole section, `WBQtHostBridge.cpp:197-198`) |
| `GetProfileBinary` / `WriteProfileBinary` | 0 |
| `SetRegistryKey` | 0 (commented out at `WorldBuilder.cpp:464`) |

The editor therefore does **not** use the registry. With no registry key MFC writes a plain INI file, and
`WorldBuilder.cpp:389-398` points it at `<user data>/WorldBuilder.ini` (`Documents/Command and Conquer Generals Zero
Hour Data/WorldBuilder.ini`). Section and key names are the existing ones (`MAIN_FRAME_SECTION`, `"GameOptions"`,
`"GroveOptions"`, ...); S4 keeps them byte for byte, so an existing `WorldBuilder.ini` keeps working.

Files in the brief's list (replaced in S4): `wbview3d.cpp` 44, `GroveOptions.cpp` 26, `MainFrm.cpp` 22,
`WBFrameWnd.cpp` 12, `wbview.cpp` 12, `WorldBuilderDoc.cpp` 8, `WorldBuilder.cpp` 7, `ScriptDialog.cpp` 6,
`OpenMap.cpp` 2, `SaveMap.cpp` 2, `CameraOptions.cpp` 2, `GlobalLightOptions.cpp` 2, `PickUnitDialog.cpp` 2
(= 147 sites). `BuildList.cpp` has none.

Left for later steps (not in the brief's list; other steps own them): `WBQt*Bridge.cpp` 100 sites in 19 files,
`OptionsPanel.cpp` 2, `BuildListTool.cpp` 2, `WorldBuilderView.cpp` 6.

### Path and process Win32

| Call | Sites |
|---|---|
| `GetModuleFileName` | `BuildList.cpp:775`, `ScriptDialog.cpp:1301,1520`, `WBQtScriptBridge.cpp:1213`, `WorldBuilder.cpp:340`, `WorldBuilderDoc.cpp:1462,2280` |
| `SetCurrentDirectory` | `ScriptDialog.cpp:1305,1525`, `WBQtScriptBridge.cpp:1224`, `WorldBuilder.cpp:347,348,832`, `WorldBuilderDoc.cpp:1466` |
| `GetCurrentDirectory` | `WBQtChromeBridge.cpp:115`, `WorldBuilderDoc.cpp:1447` |
| `CreateDirectory` / `_mkdir` | `WorldBuilder.cpp:402`, `WorldBuilderDoc.cpp:817` |
| `GetFileAttributes` | `WorldBuilderDoc.cpp:704` |
| `FindFirstFile`/`FindNextFile`/`FindClose` | `OpenMap.cpp:130`, `SaveMap.cpp:143`, `WBQtMapFileBridge.cpp:134,192,1163` |
| `CFileDialog` | `ScriptDialog.cpp:1293,1512` (S8) |

`WorldBuilder.cpp:347` is the one place the editor moves into the game folder (0116: `GEN_ZH_PATH`, else the exe
folder). The engine's own file system still opens relative names such as `Data\INI\...` against the process working
directory, so S4 keeps exactly one `SetCurrentDirectory` at start-up, fed by `WbPaths::workDir()`. The other
`SetCurrentDirectory` sites restore the exe folder after a file dialog, which undoes 0116 (a latent bug); S4 makes them
restore `workDir()` too. Removing the working-directory dependency belongs to S5 (file system base dir).

### Case-sensitive file name risks (Linux)

* The map name is typed or listed, then used as `Maps\<name>\<name>.map` (`OpenMap.cpp:100`, `SaveMap.cpp`,
  `WorldBuilderDoc.cpp:693-695`). Folder or file written with different case by another tool or by Windows fails.
* Fixed names that real maps spell in several cases: `map.ini`, `map.str`, `solo.ini`, `*.tga` previews, `*.scb`,
  `*.txt` (12 `".map"`, 5 `".tga"`, 2 `"map.ini"`, 1 `"map.str"`).
* `WorldBuilder.ini`, `texture_favorites.ini`, `BuildList.ini`: created by the editor itself, but may be copied from a
  Windows machine.
* Backslash separators in 60+ literals (`WorldBuilder.cpp` 27, `WBQtMapFileBridge.cpp` 12, `WorldBuilderDoc.cpp` 10,
  `SaveMap.cpp` 9, `OpenMap.cpp` 5). The engine's file system (0131) already case-matches and converts for game
  data; user maps and the INI file go through plain `fopen`/`CFile`, so they need `WbFs`.
* Only 9 `stricmp`-style comparisons exist in the editor sources.

### MFC value types outside UI code (token counts in `src` and `include`)

| Type | Tokens | Note |
|---|---|---|
| `CString` | 302 (81 files) | mostly dialogs; value use in tools, doc, file names |
| `CPoint` | 279 (65 files) | tools, `WbView`, `DrawObject` |
| `CRect` | 92 (38 files) | |
| `CFile` | 46 (7 files) | not in the brief; left for S5 |
| `AfxMessageBox` | 89 | hook in `mfc_lite.h` |
| `CArray`, `CMap`, `CList`, `CPtrArray` | 0 | not used |

`osdep_compat/windows.h` already has `POINT`, `RECT`, `SIZE`; `win32_api.h` has a `dirent` based `FindFirstFile`
(case-sensitive `fnmatch`, no `\` conversion). It stays as it is; `WbFs` does not depend on it.

## 2. Platform layer API (M2)

New files, all under `engine/GeneralsMD/Code/Tools/WorldBuilder/platform/` except the shim:

* `Dependencies/Utility/osdep_compat/mfc_lite.h`: `CString`, `CPoint`, `CRect`, `AfxMessageBox` hook. Does nothing
  when `_WIN32` is defined.
* `wb_settings.h/.cpp`: `WbSettings`.
* `wb_paths.h/.cpp`: `WbPaths`.
* `wb_fs.h/.cpp`: `WbFs`.
* `CMakeLists.txt`: static library `wb_platform` and the ctest `wb_platform_test`; works as a stand-alone project
  (`cmake -S platform`) and is also pulled into the editor build.

The exact declarations are in the headers; the contract:

### `WbSettings` (INI semantics of the Windows profile API)

* Same arguments as MFC: `getInt(section, key, def)`, `setInt(section, key, value)`, `getString(section, key, def)`,
  `setString(section, key, value)`.
* `setString(section, nullptr, nullptr)` deletes the section, `setString(section, key, nullptr)` deletes the key.
* Section and key names compare case-insensitively (as `GetPrivateProfileInt` does); stored with the case first used.
* Windows: static inline forwarding to `AfxGetApp()->GetProfile*/WriteProfile*`, so behaviour there is unchanged
  (file location still set by `m_pszProfileName`).
* Elsewhere: an INI file (`[Section]`, `key=value`), written through on every set (temp file and rename, as MFC
  writes immediately). `WbSettings::open(path)` selects the file; without it
  `WbPaths::settingsFile()` is used (`~/.config/Rallypoint/WorldBuilder/WorldBuilder.ini`). The Qt shell may replace
  the backend later by calling `WbSettings::setBackend(...)` with its own `WbSettingsBackend`.
* Comments and unknown lines in the file are not preserved when it is rewritten (documented limit).

### `WbPaths`

* `WbPaths(env = getenv, exePath = current executable)`: injectable for tests.
* `exeDir()`, `gameDir()` (`GEN_ZH_PATH`, empty when unset or not a directory), `workDir()` (game dir when it exists,
  else exe dir: the 0116 rule), `mod()` (`GEN_MOD` archive name, `GEN_MOD_DIR` folder with a trailing separator, as
  0116), `userDataDir()` (`GEN_USER_DATA` when absolute, else `~/Documents/Command and Conquer Generals Zero Hour
  Data/`, the folder the launcher uses in `maps.rs`), `userMapsDir()`, `settingsFile()`.
* Never changes the working directory.

### `WbFs`

* `fromEngine(str)`: `\` to `/` on non-Windows, `toEngine(path)` back; both are identity on Windows.
* `resolveCase(path, allowMissingLast)`: real path whose components match case-insensitively (exact match wins);
  empty when a parent is missing; on Windows returns the path unchanged.
* `fopenCase(path, mode)`, `existsCase(path)`.
* `listDir(dir, glob)`: names, directory flag, sorted case-insensitively, no `.` and `..`; replaces `FindFirstFile`.
* `makeDirs(path)`: replaces `_mkdir`/`CreateDirectory`.
* `isReadOnly(path)` for `DoFileSave`.

## 3. Result (M3 to M5)

* Library `wb_platform` and test `wb_platform_test` (144 checks) build with clang (`-Wall -Wextra`, no warnings) and pass
  under ctest: `cmake -S engine/GeneralsMD/Code/Tools/WorldBuilder/platform -B /tmp/wbp -G Ninja && cmake --build
  /tmp/wbp && ctest --test-dir /tmp/wbp`. `mfc_lite.h` also compiles together with `osdep_compat/windows.h`.
* Patch `patches/0140-worldbuilder-platform-layer.patch` (25 files, applies after 0138, before 0142). The Windows branches
  (`WbSettings` forwarding to MFC, `WbPaths` with `GetModuleFileNameA`/`SHGetFolderPathA`, the edited MFC sources and the
  CMake wiring) were **not compiled**: no MSVC or MinGW here. CI must confirm them.
* Replaced in the brief's files: 147 profile calls (`WbSettings`), 4 `GetModuleFileName`, 5 `SetCurrentDirectory`
  (now one start-up call plus restores through `workDir()`), `FindFirstFile` in `OpenMap`/`SaveMap`, `_mkdir`,
  `CreateDirectory`, `GetFileAttributes`, `GetCurrentDirectory`.
* Not changed (outside the brief's file list, other steps own them): `WBQt*Bridge.cpp` (100 profile calls, 3
  `FindFirstFile` loops in `WBQtMapFileBridge.cpp`, `GetModuleFileName`/`SetCurrentDirectory` in
  `WBQtScriptBridge.cpp:1213,1224`, `GetCurrentDirectory` in `WBQtChromeBridge.cpp:115`), `OptionsPanel.cpp`,
  `BuildListTool.cpp`, `WorldBuilderView.cpp` (16 profile calls), `CFileDialog` (`ScriptDialog.cpp:1295,1510`),
  `DoPromptFileName` (`WorldBuilderDoc.cpp:776`), `SetCurrentDirectory(m_currentDirectory)` for the open dialog
  (`WorldBuilder.cpp:828`), `CFile::GetStatus` and `CFile` (46 tokens).

### For S5 and later

* Move every non-UI file to `mfc_lite.h` types. Still missing: `CFile`/`CFileStatus`, `CListBox`, the `CDocument`
  base, and string resources behind `AfxMessageBox(IDS_...)` (a resource hook exists).
* Replace the remaining profile calls with `WbSettings` (about 120, listed above).
* Give the engine's file system a base directory so the single start-up `SetCurrentDirectory` can go.
* Map and INI opens still use the exact name from the list box: pass them through `WbFs::resolveCase`/`fopenCase`
  where the loader opens `map.ini`, `map.str`, `solo.ini` and the `.map` file.
* Windows paths in user data still use `\` in literals such as `"%sMaps\\"`; `WbFs::fromEngine` is applied at the
  places S4 touched only.
* Settings file on Linux: `~/.config/Rallypoint/WorldBuilder/WorldBuilder.ini` unless `WbSettings::open` is called.
  On Windows start-up still sets `m_pszProfileName` (`<user data>/WorldBuilder.ini`). To share one file on Linux, S5
  should call `WbSettings::open(WbPaths().userDataDir() / "WorldBuilder.ini")`.
* The test is not in `tests/run.sh` (plain `c++`, no cmake).
