# Plan: native Linux (and macOS) WorldBuilder from contraZH's Qt editor

Status: proposal, written from a read-only survey. Numbers below come from `grep`/`wc` on the trees named in each row. "UNVERIFIED" marks anything not checked. Read `TERMS.md` (licence, rated AMBER) and `ORIGINS.md` (provenance, panel-to-MFC-file map) first; this plan does not repeat them. Per-step agent briefs are in `briefs/S1.md` to `briefs/S18.md`.

## 1. Goal, non-goals, decision record

**Goal.** `Open World Builder` on the Maps page starts a native editor on Linux (X11/Xwayland, Vulkan) with no Wine, and later on macOS (Metal). The editor loads and saves the same `.map` files as the Windows editor, reads the player's game files through `GEN_ZH_PATH` and the selected mod through `GEN_MOD_DIR`/`GEN_MOD` (patch 0116), and ships in the same bundle as the engine.

**Non-goals.** No new editor features. No Windows-only extras: the MCP bridge (`Core/Tools/WorldBuilderMcp`, `tools/worldbuilder_mcp`), `WM_COPYDATA`, the contraZH EULA/Discord/community branding, and `res/*.bmp|ico` (TERMS section 2.4). No change to the simulation (no `kRallypointSimulationId` bump; editor patches must not alter engine behaviour in `z_generals`). No Windows-on-ARM. No rewrite of the 3D renderer: the editor keeps the engine's D3D8-API path (`WW3D`, `DX8Wrapper`) that the Linux Vulkan shim (`cmake/dx8_stub`, `gfx_vulkan.cpp`, patch 0106) already serves.

**Decision A: native Qt port or keep Wine? Recommendation: native, staged, Wine kept as fallback until S18.**

| | Keep Wine (today, `engine::wine`, `editor_command`) | Native Qt port |
|---|---|---|
| Work | none; but "Untested on a real Wine yet" (agent.md) | 18 steps, 5 of them L |
| macOS | impossible (MFC) | possible (S17) |
| Linux user needs | `wine` + 32-bit MFC DLLs + a Wine prefix, `Z:` paths | Qt 6 libs only |
| Fidelity | identical to Windows | must be re-verified (S14) |
| Risk | Wine/MFC/D3D8 quirks we cannot fix | large port; the viewport (S7) is the unknown |
Why native: Wine cannot reach macOS, adds a dependency chain users must set up, and the MFC editor stays unmaintainable. Why staged: the cheap, high-value part (a headless editor core that loads and saves maps on Linux, S4 to S6, S14) can be judged before the expensive part (S7 to S13). **Go/no-go gate G1 after S14 and S6**: if the headless core cannot round-trip real maps, or the viewport spike (S6) fails on a real GPU, stop and keep Wine. Cheap user action meanwhile (U1, section 5): try the existing Wine path on a Wine machine.

**Decision B: Qt 6 or stay on Qt 5.15.2? Recommendation: Qt 6 (floor 6.4, the Ubuntu 24.04 version; dev box has 6.12.1) for the native editor; keep Qt 5.15.2 only for the Windows x86 reference build (S2).**
- The contraZH code is small to migrate: `QRegExp` 3 files/13 uses, `QString::SkipEmptyParts` 7 files/14, `QVariant::` 1 file, no `QDesktopWidget`/`QTextCodec`/`QLinkedList`; `QRegularExpression` is already used in 1 file (survey of `qt/` and `src/WBQt*`).
- The port removes `qt/3rdparty/qtwinmigrate` (BSD-3, uses private `Qt5::GuiPrivate`), which only works on Windows with Qt 5.
- Qt 5.15 is end of life for open source and not packaged by newer distros (TERMS section 3: later 5.15 binaries are commercial only, UNVERIFIED); macOS arm64 and Wayland/HiDPI are Qt 6 territory.
- Catch: Qt 6 has no official 32-bit Windows build. The Windows editor today is x86 (patch 0116, "It is 32-bit"). So Windows keeps the MFC x86 editor (or Qt 5 x86 from S2) until a 64-bit editor is accepted (open question Q3). The Qt 6 editor ships on Linux and macOS first and on Windows x64 only if Q3 says yes.

**Decision C: dynamic or static Qt? Recommendation: dynamic everywhere.** TERMS section 3 says dynamic is the lowest-exposure LGPLv3 posture (user can replace the library; static needs a relink story and pulls Qt's bundled zlib/libpng/freetype/harfbuzz/pcre2 notices, and `QT-BUILD.md` records a zlib name clash). Linux deb/rpm: depend on the distro's Qt 6 packages (`libqt6widgets6`, `libqt6gui6`, `libqt6core6`). Tarball/AppImage: bundle the Qt `.so` files and the `xcb` platform plugin under `lib/Rallypoint/engine/editor/`. Windows: `windeployqt`. macOS: `macdeployqt`. Every bundle gets the LGPL-3.0 and GPL-3.0 texts, the NOTICE, and the Qt source link (S1, S16).

## 2. Dependency inventory (real numbers)

Editor tree: `engine/GeneralsMD/Code/Tools/WorldBuilder` = 99 `.cpp` in `src` (50,793 lines) + 99 `.h` in `include` (9,206) = 59,999 lines; `res/` 46 files, `res/WorldBuilder.rc` 2,902 lines with 46 dialog templates. `include/StdAfx.h` pulls `afxwin.h afxext.h afxdtctl.h afxcmn.h`; 98 of 99 `.cpp` include `StdAfx.h`.

| Category (grep over `src/*.cpp include/*.h`) | Count | Work area |
|---|---|---|
| `.cpp`+`.h` pairs touching MFC UI classes, `HWND`, `afx_msg`, `AfxMessageBox`, `CDC` | 77 pairs, 51,717 lines | UI, doc/view, shell (S5, S8, S9 to S13) |
| pairs using only MFC value types (`CPoint CRect CString CFile` etc.): 20 tools and helpers `*Tool.cpp`, `DrawObject`, `MapPreview` | 20 pairs, 7,844 lines | compat shim (S4), core (S5) |
| no MFC at all: `StdAfx.cpp`, `WBHeightMap.cpp` | 2 files, 438 lines | none |
| class declarations deriving MFC | 71: 30 `CDialog`, 18 `COptionsPanel`, 9 `CPropertyPage`, 3 `CWnd`, 3 `CTreeCtrl`, 2 `CFrameWnd`, 2 `CButton`, 1 each `CWinApp CView CDocument CDialogBar` | S8 to S13 |
| MFC type use (files / uses) | `CWnd` 116/322, `CDialog` 78/230, `CComboBox` 20/311, `CPoint` 65/279, `CString` 63/195, `CRect` 37/91, `CTreeCtrl` 18/82, `CEdit` 8/53, `AfxMessageBox` 15/50, `CFile` 5/34, `CDC` 13/28 | S4 |
| Registry (MFC profile, `GetProfile*/WriteProfile*`) | 152 calls in 16 files (`WorldBuilder.cpp`, `MainFrm.cpp`, `WBFrameWnd.cpp`, `wbview.cpp`, `wbview3d.cpp`, `WorldBuilderDoc.cpp`, `OpenMap.cpp`, `SaveMap.cpp`, option panels) | S4 |
| Clipboard (`OpenClipboard`, `SetClipboardData`) | 0 | none |
| File dialogs (`CFileDialog`, `GetOpenFileName`, `SHBrowse`) | 1 file (`ScriptDialog.cpp`); the map open/save dialogs are own `CDialog`s that list maps with `FindFirstFile` (`OpenMap.cpp:130`, `SaveMap.cpp:143`) | S4, S8 |
| Path/process Win32 (`GetModuleFileName`, `SetCurrentDirectory`, `_mkdir`, `CreateDirectory`) | 6 files, 15+ call sites (`BuildList.cpp:741`, `ScriptDialog.cpp:1293,1512`, `WorldBuilder.cpp:320,365`, `WorldBuilderDoc.cpp:779,1403,1418,2159`) | S4 |
| `HWND`/`GetSafeHwnd`/`m_hWnd` | 19 files; `WM_*` in 26 files (`WM_TIMER` 10, `WM_CHAR` 5, mouse 6); `SetTimer` in `MainFrm.cpp`, `wbview3d.cpp` | S7, S8 |
| Direct D3D8 (`IDirect3DDevice8`, `DX8Wrapper::_Get_D3D_Device8`) | 3 `.cpp` (`wbview3d.cpp:538,2272`, `DrawObject.cpp`, `ObjectPreview.cpp`) + 3 `.h` | S6, S7 |
| W3D / WW3D / render-object classes | 32 files; scene/render calls in `wbview3d.cpp:2089-2144`; `WW3D::Init(m_hWnd)` at `wbview3d.cpp:2255`, `Set_Render_Device` at `2262` | S6, S7 |
| Engine game data (`TheGlobalData`, `TheThingFactory`, `TheSidesList`, `TheTerrainTypes` ...) | 38 files; includes: `Common/` 199, `GameLogic/` 71, `W3DDevice/GameClient/` 47, `GameClient/` 25, `WW3D2/` 7 | S5, S14 |
| Largest files | `WHeightMapEdit.cpp` 3,420; `wbview3d.cpp` 3,263; `mapobjectprops.cpp` 2,893; `WorldBuilderDoc.cpp` 2,659; `DrawObject.cpp` 2,510; `EditParameter.cpp` 2,388; `ScriptDialog.cpp` 2,147; `CUndoable.cpp` 1,445; `LayersList.cpp` 1,343 | |

My count of "files using MFC" (77 pairs) is wider than the "50" in the brief: it counts any use of UI classes, `HWND` or message-map macros in the `.cpp` or its `.h`. The 50 is probably files that derive from an MFC class directly.

**Links** (`CMakeLists.txt:218-229`): `core_debug core_profile_legacy d3d8lib imm32 vfw32 winmm core_browserdispatch z_gameengine z_gameenginedevice zi_always`; `add_executable(z_worldbuilder WIN32)`, `_AFXDLL`, `res/WorldBuilder.rc`. On Linux the non-Windows branch already names the output `worldbuilderzh`. `z_gameengine`/`z_gameenginedevice`/`d3d8lib` are the libraries `z_generals` already builds on Linux (preset `linux-x64`, `cmake/linux.cmake`, `cmake/dx8_stub`).

**contraZH Qt tree** (`/tmp/contrazh/GeneralsMD/Code/Tools/WorldBuilder`, commit `47b7fb8`): `qt/*.cpp|h` 7,988 lines; `qt/panels/*.cpp|h` 31,527 lines (57 `.ui` files); 41 `src/WBQt*Bridge*.cpp` 18,490 lines; 114 non-bridge `src/` files vs our 99. The design is a C seam: the Qt library has no MFC include; the bridges are plain "MFC TUs" that export `extern "C" WBQt*_*` functions (207 declared in `qt/WBQtPanelBridge.h`, 27 in `WBQtBridge.h`, 17 in `WBQtChromeBridge.h`) and call the old tool/doc classes (e.g. `WBQtBrushBridge.cpp` calls `BrushTool::setWidth`). 35 of the MFC `src` files carry `RTS_HAS_QT` hooks. Qt side Windows coupling: 2 files include `<windows.h>`; 36 files use `QWinWidget`/`QMfcApp`/`QWinHost` as parent or event-loop host (`WBQtBridge.cpp`, `WBQtChrome.cpp`, all dialogs); the viewport is the MFC `WbView3d` (D3D9) with the Qt side only reporting resizes (`WBQt_OnViewportHostResized`, `src/WBQtHostBridge.cpp`). So contraZH removed the MFC *dialogs* but not MFC itself: doc, view, frame, app, tools stay MFC.

**Linux engine** (patch 0106, `agent.md`): Win32 is emulated in `Dependencies/Utility/osdep_compat/windows.h`; `cmake/dx8_stub/linux_window.cpp` owns one global X11 `Win` and exports `Linux_CreateVulkanSurface(hwnd, ...)` (Xlib surface from `w->win`); input is queued as `MetalInput_Poll*`; `WinMain.cpp` only builds `z_generals`. CI job `engine-linux` (`release.yml:373`) builds `--target z_generals` with `libx11-dev libvulkan-dev libasound2-dev libfreetype6-dev`. Launcher: `launcher/core/src/engine.rs:17 editor()` (Windows exe, or `engine/editor/WorldBuilderZH.exe` when `wine` is on PATH), `launch.rs:301 editor_command` (`Z:` paths under Wine), `release.yml:725-735` copies the MFC exe and DLLs, `:799-804` checks them.

**This box**: Qt 6.12.1 (`qmake6`, CachyOS), `clang`, `vulkaninfo`, game files at `/home/simeon/.steam/steam/steamapps/common/Command & Conquer Generals - Zero Hour`. Missing: `cmake`, `ninja`, `wine`, `Xvfb` (install before the steps that need them); Qt 5 absent; whether a Vulkan GPU works: UNVERIFIED.

## 3. Architecture in one paragraph

Three layers, kept behind the existing C seam. **`wb_core`** (static lib, no MFC, no Qt): the map document, tools, undo, `WHeightMapEdit`, `DrawObject`, `ObjectPreview`, the bridges, and a small `mfc_lite` shim (`CString CPoint CRect`, message-box and settings hooks) in `osdep_compat/`. **`wb_viewport`**: the engine renderer on a native window handed over by Qt (Linux: X11 window id from Qt xcb, Vulkan surface via `Linux_CreateVulkanSurface`; fallback: offscreen render and readback to a `QImage`, which also covers Wayland and macOS). **`wb_qt`** (Qt 6): `QApplication`, `QMainWindow`, panels, dialogs, `QSettings`. New CMake option `RTS_WB_QT_ONLY` (no MFC) next to contraZH's `RTS_ENABLE_WORLDBUILDER_QT` (MFC-hosted, Qt 5, Windows). The Windows x86 MFC editor stays buildable throughout, so each patch must build with the option off.

## 4. Steps

Patch numbers are reserved from 0138 (newest is 0137). If another change takes a number first, use the next free one; `apply.sh` applies in name order. Edit `engine/` only through `patches/` (agent.md). "Needs" lists tools beyond what this box has.

**S1 Licensing actions** (S; deps none). Goal: make reuse legal and credited before any code lands. Inputs: `TERMS.md` section 6 and 7, `README.md:320-345`, `third-party/README.md`, `.github/workflows/release.yml` (bundle steps near `:489,577,659,725`). Tasks: `docs/worldbuilder-qt/NOTICE` (contraZH `47b7fb8`, authors, upstream chain, Qt LGPLv3 + source link, qtwinmigrate BSD-3, stb, EA terms); README credits bullet; Qt row in `third-party/README.md`; `third-party/qt/LICENSE.*` from the Qt tarball; text of the issue to contraZH (TERMS section 7) in `docs/worldbuilder-qt/ISSUE-contrazh.md` for the user to post; check whether `engine/LICENSE.md` reaches the bundles. Deliverable: docs + README edit, no patch. Acceptance (this box): files exist, `grep` finds the Qt and contraZH lines, links resolve with `curl -I`. Risk: licence answers pending (Q1). No Qt, GPU or game files.

**S2 Import contraZH tree as patch 0138** (L; deps S1 for NOTICE only; code import may start in parallel but must not merge first). Goal: faithful import, build-neutral when the option is off, plus a Windows reference build. Inputs: `ORIGINS.md` extraction commands, `/tmp/contrazh/.../WorldBuilder/{qt,src/WBQt*,CMakeLists.txt,docs/QT-BUILD.md}`, our `CMakeLists.txt`, `res/`. Tasks: classify the 80 differing MFC `src` files as Qt hook / upstream drift / contraZH feature (ORIGINS says unknown), import only hooks (drift only if needed to compile against our engine base `8fedb16`); copy `qt/` and 41 bridges; exclude `res/`, MCP, Discord link, community title; add the `Origin:` comment per TERMS 4; record `47b7fb8` in the patch header; CI job `editor-windows-qt5` (windows runner, Qt 5.15.2 via aqtinstall, preset from `QT-BUILD.md`) producing a reference exe. Deliverable: `patches/0138-worldbuilder-qt-import.patch` + workflow edit. Acceptance: `sh patches/apply.sh` applies cleanly on this box twice (idempotent); `git apply --check` on a fresh tree; Windows job green (Needs a Windows runner; not runnable here). Risk: engine API drift between contraZH's base and ours. 

**S3 Qt 6 port of the Qt library + offscreen panel smoke test** (M; deps S2). Goal: `qt/` builds on Qt 6 with the seam stubbed. Inputs: `qt/**`, `qt/3rdparty/qtwinmigrate`, `WBQtPanelBridge.h`. Tasks: replace the 3 `QRegExp` files, 7 `SkipEmptyParts` files, `QVariant::` use; drop `QWinWidget` parents (top-level `Qt::Tool` windows get a plain parent pointer from the shell); isolate `dwmapi`/`HWND` code (63 hits) behind `#ifdef _WIN32`; a test exe with a weak/stub implementation of the 250 seam functions that constructs every panel (57 `.ui`) and grabs a pixmap. Deliverable: `patches/0139-worldbuilder-qt6-library.patch`, CMake target `z_wb_qt` (builds without the engine). Acceptance: `QT_QPA_PLATFORM=offscreen ./wb_qt_smoke` constructs all panels and writes PNGs (Needs `cmake`, `ninja`, Qt 6 dev; no GPU or game files). Risk: `.ui` files that rely on Qt 5 style quirks; theme code `WBQtTheme.cpp`, `WBQtComboStyle.cpp`.

**S4 Platform layer** (M; deps S2; parallel with S3). Goal: no Win32 or MFC value types in non-UI code. Inputs: files in section 2 rows Registry, Path/process, File dialogs; `osdep_compat/windows.h`, `win32_api.h`; patches 0116, 0131 (case-insensitive loose files), 0005. Tasks: `mfc_lite.h` (`CString`, `CPoint`, `CRect`, `AfxMessageBox` hook) for non-Windows; `WbSettings` interface replacing 152 `GetProfile/WriteProfile` calls (Windows: keeps registry; Qt: `QSettings`, `~/.config/Rallypoint/WorldBuilder`); `WbPaths` (exe dir, game dir from `GEN_ZH_PATH`, `GEN_MOD_DIR`/`GEN_MOD` semantics of 0116, user maps dir `Documents/.../Maps` as the launcher finds it); portable directory listing replacing `FindFirstFile`; stop calling `SetCurrentDirectory` (resolve against `GEN_ZH_PATH` as 0116 does); case-insensitive lookup for map/INI names. Deliverable: `0140-worldbuilder-platform-layer.patch`. Acceptance: Windows build unchanged (CI); on Linux a small unit test (`wb_platform_test`) for settings, path resolution with a fake game dir, case-insensitive open (Needs `cmake`). Risk: M, many small edits across 16 files.

**S5 `wb_core`: engine-facing logic builds without MFC on Linux** (L; deps S4). Goal: tools, undo, height-map editing, doc model compile and link with `z_gameengine` on Linux. Inputs: 20 value-type pairs + `WHeightMapEdit`, `CUndoable`, `DrawObject`, `ObjectPreview`, `WorldBuilderDoc` (split), `WorldBuilder.cpp` init (INI, game path), the 41 bridges, `CMakeLists.txt`, `cmake/linux.cmake`. Tasks: introduce `RTS_WB_QT_ONLY`; split `CWorldBuilderDoc` into an MFC-free `WbDocument` (map, sides, undo list, file I/O) with a thin MFC wrapper; make `Tool` and its 21 subclasses independent of `CWnd*`/`CPoint` (use `mfc_lite` and a `WbViewPort` interface); `WbApp::init` (engine init as `WorldBuilder.cpp` does, `loadMods()` per 0116); preset `linux-x64-editor`. Deliverable: `0141-worldbuilder-core-no-mfc.patch`. Acceptance: `cmake --preset linux-x64-editor && cmake --build ... --target wb_core` succeeds; `nm`/`ldd` shows no MFC; `z_generals` still builds (Needs cmake, ninja). Risk: high coupling of tools to the 3D view; split by interface, not rewrite.

**S6 Engine side of the viewport: external window and headless render** (M; deps none; parallel with S3 to S5). Goal: the engine renders into a window it did not create, and can render offscreen. Inputs: `patches/0106-linux-engine.patch` (`linux_window.cpp`, `Linux_CreateVulkanSurface`), `gfx_vulkan.cpp`, patch 0080 (screenshot/readback), `dx8wrapper.cpp:265,893`. Tasks: `Linux_AdoptWindow(Display*, Window)`, resize notification, no WM interaction for adopted windows; an offscreen mode (no surface, render target readback) selectable by env; do not change `z_generals` behaviour; a test program `wb_vk_probe` that inits `WW3D` on an adopted X window (made with Xlib, Qt-free) and renders one frame of a test map. Deliverable: `0142-linux-adopt-external-window.patch`. Acceptance: probe renders a frame and writes a PNG that is not blank (Needs cmake, ninja, a Vulkan GPU or lavapipe, an X server (`Xvfb` or the desktop), game files; the real gate G1). Risk: M; Xlib on a second connection to a Qt-owned window; swapchain recreate on resize.

**S7 Viewport widget, camera and picking** (L; deps S3, S5, S6). Goal: `WbViewportWidget` in Qt replaces `WbView3d` (`wbview3d.cpp` 3,263 lines, `wbview.cpp` 1,085, `WorldBuilderView.cpp` 1,083). Tasks: native child window via `QWindow::fromWinId`/`createWindowContainer` (xcb forced with `QT_QPA_PLATFORM=xcb`); forward mouse, wheel, key events to the same handlers `WM_*` used; camera (pitch/yaw/zoom/scroll), picking (`pickObject`, terrain ray), draw-timer replacing `SetTimer`; `DrawObject` overlays (brush circle, waypoints, selection); fall back to readback `QImage` when no adoptable X window. Deliverable: `0143-worldbuilder-viewport-qt.patch`. Acceptance: with game files, open `Maps/<a retail map>/..` in a test shell and screenshot matches the Windows reference within a tolerance (compare to S2 exe output when a Windows box is available; otherwise visual check) (Needs GPU, X server, game files). Risk: highest in the plan; focus, input grabs under Xwayland.

**S8 Qt application shell** (L; deps S3, S4, S5; parallel with S7 using a placeholder viewport widget). Goal: `main()` with `QApplication`, `QMainWindow` replacing `CMainFrame` (`MainFrm.cpp` 528) and `WBFrameWnd` (178), `WorldBuilder.cpp` (716), menus/toolbar from `WorldBuilder.rc` and `WBQtShortcuts`, status bar, recent files, New/Open/Save/Save As (`OpenMap`, `SaveMap`, `NewHeightMap`, `MapSettings` as Qt dialogs via `WBQtMapFileDialogs`), splash, window position through `WbSettings`. Deliverable: `0144-worldbuilder-qt-shell.patch`. Acceptance: `QT_QPA_PLATFORM=offscreen` run opens, closes, saves a new empty map (Needs cmake, Qt 6, game files; no GPU if the viewport is stubbed). Risk: L; MFC command routing (`ON_COMMAND`, `ON_UPDATE_COMMAND_UI`) has to be mapped one by one.

**S9 Terrain tools** (M; deps S7, S8). `BrushTool`, `FeatherTool`, `MoundTool`, `BlendEdgeTool`, `AutoEdgeOutTool`, `TileTool`, `BorderTool`, `RampTool`, `MeshMoldTool`, `ScorchTool`, `FloodFillTool`, `EyedropperTool`, `TerrainMaterial`, `BlendMaterial`, `WaterTool/WaterOptions`, `WHeightMapEdit` calls; panels per `ORIGINS.md` table; remove the MFC halves under `RTS_WB_QT_ONLY`. Deliverable `0145`. Acceptance: scripted edit (raise terrain, paint, undo, redo) through the seam functions in `wb_core_test`, heightmap bytes checked; GUI smoke under Xvfb (Needs cmake, Xvfb, game files). Risk: M.

**S10 Objects, layers, build list** (L; deps S7, S8; parallel with S9, S11, S12 if files are disjoint). `ObjectTool`, `PointerTool` (550), `ObjectOptions`, `ObjectPreview`, `mapobjectprops` (2,893), `LayersList` (1,343), `BuildList`, `BuildListTool`, `GroveTool/Options`, `PickUnitDialog`, `BaseBuildProps`. Deliverable `0146`. Acceptance: place, move, rotate, delete, undo objects on a retail map and compare the saved object list with expectations; object preview renders (GPU). Risk: L; `mapobjectprops` is the biggest dialog.

**S11 Waypoints, roads, fences, polygon triggers** (M; deps S7, S8). `WaypointTool/Options`, `RoadTool/Options`, `FenceTool/Options`, `PolygonTool`, `ContourOptions`, `RulerTool` (`RampTool` belongs to S9). Deliverable `0147`. Acceptance: as S9 with a waypoint and road round trip. Risk: M.

**S12 Scripts, teams, players, sides** (L; deps S8; does not need the viewport, so it can start right after S8). `ScriptDialog` (2,147), `EditParameter` (2,388), `EditAction/Condition/CoordParameter/ObjectParameter/Group`, `ScriptProperties/Conditions/Actions*`, `ExportScriptsOptions`, `teamsdialog`, `Team*`, `playerlistdlg`, `addplayerdialog`, `CFixTeamOwnerDialog`; Qt side `WBQtScriptWindow.cpp` (70 KB) and the `*Classic` dialogs. Deliverable `0148`. Acceptance: load a campaign map's scripts, open each script, save, byte-compare the script chunk; GUI smoke offscreen. Risk: L; script data is deeply coupled to MFC tree controls.

**S13 Remaining dialogs and extras** (M; deps S8). `GlobalLightOptions`, `LightOptions`, `ShadowOptions`, `CameraOptions`, `SelectMacrotexture`, `TerrainModal`, `TerrainSwatches`, minimap (`MapPreview`), tracing overlay, `HQPreview`, `MapGen`, `MapIniEditor`, `propedit`, `WBPopupSlider`. Deliverable `0149`. Acceptance: offscreen smoke of each dialog plus settings persistence. Risk: S/M each.

**S14 Map I/O round-trip verification** (M; deps S5; start before S7). Goal: prove saved maps match. Tasks: `wb_maptool` CLI (`load X.map`, `save Y.map`) built on `wb_core`; corpus = maps inside the game's `.big` archives (from `/home/simeon/.steam/steam/steamapps/common/Command & Conquer Generals - Zero Hour`) and user maps from `Documents/.../Maps`; compare chunk by chunk (height map, blend tiles, objects, waypoints, polygon triggers, sides, scripts, lighting); the Windows reference output from the S2 exe where available. Deliverable: `0150-worldbuilder-maptool.patch` + `docs/worldbuilder-qt/ROUNDTRIP.md` with the results. Acceptance: report with N maps, diffs listed and explained (Needs cmake, game files). Risk: M; chunk-order or compression differences that the game still accepts must be classed as benign.

**S15 Launcher integration** (S; deps none to start, using a stub exe; the end-to-end test needs S8). Inputs: `launcher/core/src/engine.rs:13-32`, `launch.rs:298-330` and its tests `:364-376`, `ConfigView::editor_available`, the Maps page. Tasks: `editor()` finds `engine/editor/worldbuilderzh` (Linux) and the macOS app when present, Wine only as fallback; `editor_command` gives plain paths (no `Z:`) for a native editor; env `GEN_ZH_PATH`, `GEN_MOD_DIR`, `GEN_MOD`, `QT_QPA_PLATFORM=xcb`, `LD_LIBRARY_PATH` for bundled Qt; Rust unit tests. Deliverable: Rust diff (no patch). Acceptance: `cargo test -p <core crate>` on this box with a fake executable (no Qt, GPU or game files). Risk: S.

**S16 CI and packaging** (L; deps S3 for a skeleton, S8 for the real binary). Tasks: job `editor-linux` in `release.yml` (ubuntu-24.04, `qt6-base-dev libxcb*` via `scripts/ci-apt.sh`, preset `linux-x64-editor`, target `worldbuilderzh`), `scripts/package-linux.sh editor OUT`, tarball/AppImage bundles Qt libs + `xcb` plugin, deb/rpm `bundle.linux` dependencies in `launcher/src-tauri/tauri.conf.json` (`libqt6widgets6` etc.), license files from S1 in every bundle, `scripts/backup-sources.sh` pins the Qt source, `scripts/linux-deps.sh` gains Qt 6 packages (pacman `qt6-base`, dnf `qt6-qtbase-devel`), bundle check near `release.yml:799-804` accepts the native editor, plan-hash inputs in `ci.yml`. Deliverable: workflow + scripts. Acceptance: `actionlint` (if installed) and a dry run on a branch; here: `sh -n` on scripts and `package-linux.sh editor` against a stub binary (Needs GitHub runner for the build itself). Risk: L; glibc floor 2.39, Qt ABI.

**S17 macOS enablement (optional)** (M; deps S7, S16). Metal layer from the Qt `NSView` (`CAMetalLayer`), `macdeployqt`, notarisation of the extra binary, case-insensitive paths; inputs `patches/0003`, `0004`, Metal backend files. Acceptance needs a Mac and Apple GPU; cannot run here. Risk: M, unverified Metal adoption path.

**S18 Test, docs, release** (M; deps S9 to S16). Manual matrix (Linux X11, Xwayland, KDE/GNOME; Wine fallback still works), `agent.md` paragraph replacing "Not cross-platform", `README.md`, `docs/release-notes.md`, remove or demote Wine path after a soak, decide on default. Acceptance: checklist in `docs/worldbuilder-qt/RELEASE-CHECK.md` signed off with the date and machine; full map round trip (S14) re-run on the release build. Needs a desktop, GPU, game files.

## 5. Critical path and parallelism

Critical path: S2 → S4 → S5 → (S6 in parallel) → S7 → S9/S10/S11 → S18. S12 and S13 hang off S8 and skip the viewport. Gate G1 sits after S5, S6, S14.

| Wave | Steps that can run at the same time | Constraint |
|---|---|---|
| 0 | S1, S6 (engine-only), user actions U1 to U3 | S6 touches only `cmake/dx8_stub`, `gfx_vulkan.cpp` |
| 1 | S2 | everything below needs its patch |
| 2 | S3, S4, S15 (against a stub exe) | S3 owns `qt/`, S4 owns the platform files |
| 3 | S5, then S14 | S5 owns `CMakeLists.txt`, `WorldBuilderDoc*`, `Tool*` |
| 4 | S7, S8 | agree the `WbViewportWidget` header first |
| 5 | S9, S10, S11, S12, S13, S16 | one agent per cluster; each owns its files; `CMakeLists.txt` edits go through a one-line rebase |
| 6 | S17 (optional), S18 | |

Patch conflicts are the real parallelism limit: `apply.sh` applies in order, and a later patch may edit lines an earlier one added. Parallel agents must develop on separate branches off the same base, own disjoint files, and renumber at merge.

## 6. Risks and open questions

Risks: (R1) viewport adoption under Xwayland/GNOME fails or flickers (mitigation: readback fallback); (R2) our engine base `8fedb16` lags contraZH's, so Qt hooks may assume newer APIs; (R3) the D3D8 shim lacks calls `wbview3d.cpp`/`DrawObject.cpp` use directly (3 files); (R4) contraZH licence answers differ from the repo-level assumption; (R5) script and object dialogs are large and coupled to MFC tree controls; (R6) maintainers of contraZH keep changing the tree, so we diverge (we import once and own it); (R7) Qt 6 widgets styling differs from the Qt 5 look; (R8) nothing here has been run on a GPU; (R9) `Qt 6` for Windows is x64 only.

Decisions for the user:
- Q1 Accept the repo-level licence for header-less files, or wait for the answer to the contraZH issue (TERMS DECISION 1). S2 should not merge before this is settled.
- Q2 Dynamic Qt (recommended) versus static.
- Q3 Windows: keep the x86 MFC (or Qt 5 x86) editor, or move to an x64 Qt 6 editor.
- Q4 Is Wine kept as a fallback after release, and for how long.
- Q5 macOS (S17) in scope now or later; it needs a Mac and Metal testing.
- Q6 Keep or drop the contraZH look (dark theme, `WBQtTheme.cpp`) and the "Community" branding; TERMS says drop the Discord link and logo unless the authors agree.
- Q7 Who provides a GPU/desktop test machine and a Windows runner for S2.
- U1 Try the current Wine path on a machine with Wine (agent.md says untested). U2 Post the contraZH issue (`ISSUE-contrazh.md`). U3 Install `cmake ninja xorg-server-xvfb` on this box.

## 7. Brief template

Each `briefs/Sn.md` follows this (8 to 15 lines). Paste it as the whole task; the agent has no other context.

```
Task Sn: <title> (size <S|M|L>) for the Rallypoint repo at /home/simeon/repos/rallypoint.
Read first: agent.md (Layout, Map editor 0116, Linux 0106-0110), docs/worldbuilder-qt/PLAN.md sections 1-3 and step Sn, TERMS.md section 4/6.
Goal: <one sentence>.
Inputs: <exact files>.
Do: <numbered tasks>.
Rules: change engine/ only by a numbered patch in patches/ (regenerate as agent.md says, then restore the tree and re-apply with sh patches/apply.sh); keep every existing file header and "TheSuperHackers @" tag; add no new "TheSuperHackers @" tags (use "Rallypoint:"); never copy res/*.bmp|ico or MCP files; the Windows MFC build must still build with RTS_WB_QT_ONLY off; do not change z_generals behaviour; no unrequested refactors.
Deliverable: <patch number and name / doc / CI change>.
Acceptance (run it and paste the result): <commands>. Needs: <tools>.
Depends on: <steps>. Do not start before they are merged.
Report: files and line ranges changed, commands run with results, what you could not run.
```
