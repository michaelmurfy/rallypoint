# Origins of the contraZH Qt WorldBuilder, and a feature-copying guide

Shallow investigation (about 10 tool calls). Anything not checked is marked **UNVERIFIED**. Authors and licenses are in `TERMS.md` in this folder and are not repeated here.

## 1. Provenance

| Question | Answer | Source |
|---|---|---|
| Repo | `triatomic/contraZH`, a GitHub fork. Description: "Command and Conquer: Generals - Zero Hour - Modding Extensions". 1 star, 2 forks | https://api.github.com/repos/triatomic/contraZH |
| Fork chain | contraZH -> `Andreas-W/GeneralsGameCode_Modding` (created 2025-03-30, last push 2026-12-20) -> TheSuperHackers/GeneralsGameCode (chain per the task brief; GitHub's `source` field names `electronicarts/CnC_Generals_Zero_Hour`) | same API response |
| contraZH dates | created 2026-11-25, last push 2026-12-25 (as reported by the API) | same API response |
| Local clone | one squashed commit, HEAD `47b7fb8` (full hash `47b7fb8d5cf8be191f5665cbd1896912ebbc307f`, per `TERMS.md`) | `/tmp/contrazh` |
| Who started the Qt port | `triatomic` is the only git author in the squashed clone. `docs/ChangeLog - Adriane.txt` suggests a second contributor, "Adriane". Identity and role: **UNVERIFIED** | `TERMS.md`; changelog file |
| When | Not recoverable: history is squashed. The repo existed only from 2026-11-25, so the port landed on or after that date in this repo. Earlier development elsewhere: **UNVERIFIED** | API `created_at` |
| First repo it appeared in | Earliest *visible* repo is contraZH. Whether Andreas-W's repo had it first: **UNVERIFIED** (not checked). The contraZH README points to a docs site, https://triatomic.github.io/contraZH/ | `/tmp/contrazh/README.md` line 5 |
| Upstream TheSuperHackers? | No Qt WorldBuilder found. A search for "Qt WorldBuilder" in that repo returns only issue #642 (open feature request, "Replace the outdated MFC with ... Imgui or Qt", 2025-04-10) and draft PR #1574 (wxWidgets DebugWindow conversion, not WorldBuilder, not merged) | https://github.com/TheSuperHackers/GeneralsGameCode/issues/642 , https://github.com/TheSuperHackers/GeneralsGameCode/pull/1574 |

Not checked: contributor lists, Andreas-W's README, contraZH's docs site.

## 2. What the Qt code consists of

All paths are under `/tmp/contrazh/GeneralsMD/Code/Tools/WorldBuilder/` (total about 39,500 lines in `qt/*` plus `qt/panels/*`).

| Role | Location | Count |
|---|---|---|
| Bridge facade (Qt side) | `qt/WBQtBridge.{h,cpp}`, `qt/WBQtPanelBridge.h`, `qt/WBQtChromeBridge.h` | 4 files |
| Panels and dialogs | `qt/panels/WBQt*Panel|Dialog*.{h,cpp,ui}` | 186 files in `qt/panels/`; 49 `.cpp` units (some have `Classic` variants) |
| Theme and widgets | `qt/WBQtTheme.*`, `WBQtComboStyle.*`, `WBQtTreeStyle.*`, `WBQtToast.*`, `WBQtMessageBox.*`, `WBQtShortcuts.*`, `WBQtWindowPos.*`, `WBQtPreviewImage.h`, `WBQtNameMatch.h` | about 14 files |
| MFC-host glue (Qt side) | `qt/WBQtMainWindow.*`, `WBQtChrome.*`, `WBQtOptionsPanels.cpp`, `WBQtScriptWindow.{h,cpp,ui}`, `WBQtDebug.h`, `qt/UI_FILES.md` | about 10 files |
| 3rdparty qtwinmigrate | `qt/3rdparty/qtwinmigrate/{qmfcapp,qwinhost,qwinwidget}.{h,cpp}` + `LICENSE` | 7 files |
| Engine-side bridges (MFC side) | `src/WBQt*Bridge*.cpp` | 41 files (`WBQtHostBridge.cpp` is the host entry) |
| Build | `CMakeLists.txt`: option `RTS_ENABLE_WORLDBUILDER_QT` (lines 348, 373), bridge sources listed from line 122, Qt runtime deploy step (line 645) | 1 file; top-level CMake changes **UNVERIFIED** |
| MCP bridge | No dedicated MCP directory or file found. `grep -i mcp` hits only `src/wbview3d.cpp` and four `qt/panels` files (WaterTuning, PlayerList, PickUnit, HQPreview). What the MCP bridge is: **UNVERIFIED** | grep |

Divergence of our MFC sources: `diff -rq` of `.../WorldBuilder/src` gives 80 files that differ, 56 only in contraZH (bridges and new tools such as `ToastDialog`, `WBFontAtlas`, `WBPerf`), 0 only in Rallypoint. Many of the 80 are expected to be Qt hook-ins; how many are unrelated contraZH changes: **UNVERIFIED**. Expect to hand-merge, not drop in.

## 3. Feature-copying guide

### Panels and the MFC files they replace
Mapping is by name; confirm each in `qt/UI_FILES.md` (**UNVERIFIED** beyond name matching). Qt paths are under `qt/panels/`; MFC paths under `src/`.

| Qt file (`WBQt...`) | Engine bridge | MFC file(s) replaced |
|---|---|---|
| `BrushPanel` | `WBQtBrushBridge.cpp` | `brushoptions.cpp` |
| `ObjectPanel`, `ObjectPropsPanel` | `ObjectBridge`, `ObjectPropsBridge` | `ObjectOptions.cpp`, `mapobjectprops.cpp` |
| `TerrainMaterialPanel`, `BlendMaterialPanel` | `TerrainMaterialBridge`, `BlendMaterialBridge` | `TerrainMaterial.cpp`, `BlendMaterial.cpp` |
| `WaterPanel`, `WaterTuningPanel`, `WavePanel` | `WaterBridge`, `WaterTuningBridge`, `WaveBridge` | `WaterOptions.cpp`, `WaveEditorOptions.cpp` |
| `RoadPanel`, `FencePanel`, `RampPanel` | matching `*Bridge` | `RoadOptions.cpp`, `FenceOptions.cpp`, `RampOptions.cpp` |
| `FeatherPanel`, `MoundPanel`, `ScorchPanel`, `GrovePanel`, `MeshMoldPanel`, `RulerPanel` | matching `*Bridge` | `FeatherOptions`, `MoundOptions`, `ScorchOptions`, `GroveOptions`, `MeshMoldOptions`, `RulerOptions` |
| `WaypointPanel`, `BuildListPanel`, `LayersPanel`, `CameraPanel`, `GlobalLightPanel` | matching `*Bridge` | `WaypointOptions`, `BuildList`, `LayersList`, `CameraOptions`, `GlobalLightOptions` |
| `TeamsDialog`, `TeamSheetDialog` (+`Classic`) | `TeamsBridge` | `teamsdialog.cpp`, `Team*.cpp` |
| `PlayerListDialog`, `PickUnitDialog` | `PlayerListBridge`, `PickUnitBridge` | `playerlistdlg.cpp`, `PickUnitDialog.cpp` |
| `ScriptEditDialog` (+`Classic`), `CondActDialog` (+`Classic`), `ParamDialog`; `../WBQtScriptWindow.*` | `ScriptBridge`, `ScriptEditBridge`, `CondActBridge`, `ParamBridge` | `ScriptDialog`, `ScriptProperties`, `ScriptConditions`, `ScriptActions*`, `EditCondition`, `EditAction`, `EditParameter` |
| `MapFileDialogs`, `MapGenDialog`, `MapIniEditorDialog` | `MapFileBridge`, `MapGenBridge`, `MapIniEditorBridge` | `OpenMap`, `SaveMap`, `NewHeightMap`, `MapSettings` |
| `MinimapHost`, `TracingOverlayWindow`, `HQPreviewDialog`, `EntityFinderDialog` | matching `*Bridge` | `MinimapDialog`, `TracingOverlayOptions`; new, no MFC equivalent for the last two |

### Suggested copy order
1. `qt/3rdparty/qtwinmigrate`, `WBQtBridge.*`, `WBQtTheme.*`, `WBQtMainWindow.*`, `WBQtChrome*`, `src/WBQtHostBridge.cpp`, and the CMake option. Get an empty Qt shell hosted in the MFC app.
2. Shared widgets (`ComboStyle`, `TreeStyle`, `Toast`, `MessageBox`, `ScrubSpinBox`, `PanelBridge.h`).
3. Simple tool-option panels: Brush, Feather, Mound, Ruler, Ramp, Scorch.
4. Object, Waypoint, Layers, BuildList, Camera, Terrain and Water panels.
5. Dialogs: PlayerList, PickUnit, Teams, MapFile.
6. Script editor family (largest, most coupled to MFC script data). Do last.
7. MapGen, HQPreview, TracingOverlay, MapIniEditor (extras).

Each step must build with `RTS_ENABLE_WORLDBUILDER_QT=OFF` and with it ON. Qt 5.15.2 is required (per the task brief). The MFC editor is Windows-only, so build checks need a Windows runner.

### Extraction commands
Run from the repo root. They only copy files; nothing is committed.

```sh
SRC=/tmp/contrazh/GeneralsMD/Code/Tools/WorldBuilder
DST=/home/simeon/repos/rallypoint/engine/GeneralsMD/Code/Tools/WorldBuilder
git -C /tmp/contrazh rev-parse --short HEAD        # expect 47b7fb8
mkdir -p "$DST/qt"
cp -r "$SRC/qt/." "$DST/qt/"                       # Qt tree, incl. 3rdparty and panels
cp "$SRC"/src/WBQt*Bridge*.cpp "$DST/src/"         # 41 engine-side bridges
# Review, do not overwrite blindly (80 MFC files differ):
diff -u "$DST/CMakeLists.txt" "$SRC/CMakeLists.txt"
diff -rq "$SRC/src" "$DST/src"
```
For a staged port, copy only the files named in each step above instead of `qt/.`.

### Fit with this repo
Engine changes here are numbered patches in `/home/simeon/repos/rallypoint/patches` (applied by `apply.sh`; latest seen: `0008-*`). Add the port as a new numbered patch, for example `0009-worldbuilder-qt.patch`, or one patch per step above. Do not edit `engine/` by hand. Record in the patch header: source `https://github.com/triatomic/contraZH`, commit `47b7fb8`, and the license notes from `TERMS.md` (GPL-3 with EA Section 7 terms; most Qt files have no header, so keep `qt/3rdparty/qtwinmigrate/LICENSE`). Patches are GPL, not MIT (`patches/LICENSE.md`).
