# S5 inventory: what goes into `wb_core`

Step S5 of `PLAN.md` (brief `briefs/S5.md`), patch `patches/0141-worldbuilder-core-no-mfc.patch`. Counts are from the tree after
`sh patches/apply.sh` (0138 to 0142 applied), `engine/GeneralsMD/Code/Tools/WorldBuilder/{src,include}`. "MFC types" counts tokens in the `.cpp`
and its same-named `.h`.

Decisions: **moved as is** (compiles in `wb_core` unchanged), **needs WbViewPort / WbDocument** (the logic is engine-facing but named the MFC
view, document or main frame; the names are replaced by the interfaces of section 3 and the MFC classes derive from them),
**Windows-only UI stays** (derives MFC UI classes; not built under `RTS_WB_QT_ONLY`; the Qt step in the last column replaces it).

## 1. Build

`cmake --preset linux-x64-editor -DCMAKE_DISABLE_FIND_PACKAGE_ZLIB=ON` (the preset inherits `linux-x64` and sets `RTS_BUILD_WORLDBUILDER=ON`,
`RTS_WB_QT_ONLY=ON`). With the option on, `WorldBuilder/CMakeLists.txt` includes `wb_core.cmake` and returns before it defines `z_worldbuilder`; with it
off nothing changes. Targets: `wb_core` (static; links `wb_platform z_gameengine z_gameenginedevice d3d8lib`), `wb_core_linkcheck` (not in the default
build; links all of wb_core and runs the headless smoke test when `WB_CORE_SMOKE` is set).
`StdAfx.h` includes `mfc_lite.h` instead of the afx headers when `RTS_WB_QT_ONLY` is defined.

## 2. Source files

| File | Lines | MFC types (src + include) | Decision | Step |
|---|---|---|---|---|
| `AutoEdgeOutTool.cpp` | 78 | CPoint 3 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `BaseBuildProps.cpp` | 127 | CWnd 5, CDialog 5, CString 1, CComboBox 5, CButton 4 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `BlendEdgeTool.cpp` | 91 | CPoint 5 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `BlendMaterial.cpp` | 283 | CWnd 3, CDialog 3, CString 1, CRect 1, CTreeCtrl 1, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `BorderTool.cpp` | 173 | CPoint 6 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `BrushTool.cpp` | 203 | CPoint 7 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `BuildList.cpp` | 841 | CWnd 7, CDialog 2, CString 5, CComboBox 14, CListBox 22, CButton 4, afx_msg 13, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `BuildListTool.cpp` | 320 | CPoint 7, CRect 1 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `CButtonShowColor.cpp` | 76 | CRect 1, CButton 2, afx_msg 1 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `CFixTeamOwnerDialog.cpp` | 105 | CWnd 3, CDialog 4, CString 1, CListBox 4, afx_msg 1 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `CUndoable.cpp` | 1445 | CString 1 | in wb_core. Needs WbDocument / WbViewPort; UI calls go through WbShell | S5.3 |
| `CameraOptions.cpp` | 429 | CWnd 6, CDialog 7, CString 3, CRect 1, afx_msg 6 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `CellWidth.cpp` | 83 | CWnd 4, CDialog 6, CString 2 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `ContourOptions.cpp` | 160 | CWnd 3, CDialog 5, CString 1, CRect 1, CSliderCtrl 3, CButton 4, afx_msg 2, CScrollBar 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `DrawObject.cpp` | 2510 | CPoint 4 | in wb_core. Needs WbDocument / WbViewPort; UI calls go through WbShell | S5.3 |
| `EditAction.cpp` | 453 | CWnd 3, CDialog 6, CString 1, CRect 1, CDC 1, CTreeCtrl 4, afx_msg 2 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditCondition.cpp` | 475 | CWnd 3, CDialog 6, CString 2, CRect 1, CDC 1, CComboBox 2, CTreeCtrl 6, afx_msg 2 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditCoordParameter.cpp` | 120 | CWnd 2, CDialog 7, CString 2, CEdit 12 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditGroup.cpp` | 84 | CWnd 2, CDialog 6, CString 1, CEdit 2, CButton 6 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditObjectParameter.cpp` | 286 | CWnd 3, CDialog 8, CRect 1, CTreeCtrl 1 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditParameter.cpp` | 2397 | CWnd 3, CDialog 7, CString 8, CComboBox 82, CEdit 6, CButton 2, afx_msg 3 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ExportScriptsOptions.cpp` | 98 | CWnd 2, CDialog 6, CButton 13 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EyedropperTool.cpp` | 74 | CPoint 3 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `FeatherOptions.cpp` | 248 | CWnd 7, CDialog 2, CString 4, afx_msg 1, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `FeatherTool.cpp` | 248 | CPoint 7 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `FenceOptions.cpp` | 418 | CWnd 5, CDialog 3, CString 3, CRect 1, CTreeCtrl 1, afx_msg 1, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `FenceTool.cpp` | 216 | CPoint 7 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `FloodFillTool.cpp` | 120 | CPoint 3 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `GlobalLightOptions.cpp` | 1198 | CWnd 8, CDialog 7, CString 4, CRect 2, CButton 2, afx_msg 11 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `GroveOptions.cpp` | 813 | CWnd 12, CDialog 1, CString 5, CComboBox 48, CButton 16, afx_msg 4, COptionsPanel 1 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `GroveTool.cpp` | 432 | CPoint 16, CRect 2 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `HandScrollTool.cpp` | 142 | CPoint 8 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `ImpassableOptions.cpp` | 111 | CWnd 4, CDialog 4, CString 1, afx_msg 2 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `LayersList.cpp` | 1754 | CWnd 2, CDialog 4, CString 4, CPoint 2, CRect 1, CTreeCtrl 25, CMenu 7, afx_msg 10 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `LightOptions.cpp` | 214 | CWnd 4, CDialog 2, CString 1, afx_msg 1, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `MainFrm.cpp` | 594 | CWnd 4, CView 1, CDocument 1, CFrameWnd 10, CPoint 2, CRect 8, HWND 3, afx_msg 12, CCmdUI 3, CToolBar 2, COptionsPanel 1 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `MapPreview.cpp` | 431 | CString 5 | in wb_core. Needs WbDocument / WbViewPort; UI calls go through WbShell | S5.3 |
| `MapSettings.cpp` | 166 | CWnd 2, CDialog 7, CComboBox 12, CEdit 4, afx_msg 4 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `MeshMoldOptions.cpp` | 387 | CWnd 10, CString 1, CRect 1, CTreeCtrl 1, CButton 4, afx_msg 8, COptionsPanel 5 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `MeshMoldTool.cpp` | 276 | CPoint 7 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `MoundOptions.cpp` | 294 | CWnd 9, CDialog 2, CString 3, afx_msg 3, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `MoundTool.cpp` | 248 | CPoint 7 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `MyToolbar.cpp` | 105 | CWnd 1, CRect 1, CSliderCtrl 1, afx_msg 1, CDialogBar 3, CScrollBar 2 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `NewHeightMap.cpp` | 227 | CWnd 4, CDialog 7, CString 2, CButton 23 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `ObjectOptions.cpp` | 893 | CWnd 6, CDialog 3, CString 2, CRect 1, CComboBox 4, CTreeCtrl 1, afx_msg 3, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `ObjectPreview.cpp` | 330 | CWnd 2, CRect 2, CDC 2, afx_msg 1 | in wb_core. The MFC window half (CWnd, OnPaint) is compiled out under RTS_WB_QT_ONLY, the render stays | S5.3 |
| `ObjectTool.cpp` | 170 | CString 1, CPoint 7 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `OpenMap.cpp` | 174 | CWnd 3, CDialog 6, CString 7, CListBox 4, CButton 4, afx_msg 4 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `OptionsPanel.cpp` | 110 | CWnd 2, CDialog 5, CRect 1, afx_msg 5, CCmdUI 4, COptionsPanel 21 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `PickUnitDialog.cpp` | 407 | CWnd 9, CDialog 9, CString 1, CRect 2, CTreeCtrl 1, afx_msg 1 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `PointerTool.cpp` | 553 | CPoint 8, CRect 2 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `PolygonTool.cpp` | 470 | CPoint 15 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `RampOptions.cpp` | 87 | CWnd 3, CString 1, afx_msg 2, COptionsPanel 3 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `RampTool.cpp` | 187 | CPoint 6 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `RoadOptions.cpp` | 835 | CWnd 5, CDialog 3, CRect 1, CTreeCtrl 1, CButton 7, afx_msg 5, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `RoadTool.cpp` | 344 | CPoint 6 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `RulerOptions.cpp` | 132 | CWnd 7, CDialog 2, CString 1, afx_msg 2, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `RulerTool.cpp` | 187 | CString 1, CPoint 4 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `SaveMap.cpp` | 212 | CWnd 4, CDialog 8, CFile 1, CString 4, CListBox 4, CEdit 2, CButton 4, afx_msg 4 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `ScorchOptions.cpp` | 311 | CWnd 5, CDialog 3, CString 4, CComboBox 6, afx_msg 2, COptionsPanel 1 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `ScorchTool.cpp` | 149 | CPoint 6 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `ScriptActionsFalse.cpp` | 277 | CWnd 3, CPropertyPage 6, CString 1, CListBox 6, afx_msg 9 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ScriptActionsTrue.cpp` | 277 | CWnd 3, CPropertyPage 6, CString 1, CListBox 6, afx_msg 9 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ScriptConditions.cpp` | 444 | CWnd 3, CPropertyPage 6, CString 1, CListBox 10, afx_msg 10 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ScriptDialog.cpp` | 2225 | CWnd 5, CDialog 10, CFile 7, CString 3, CPoint 6, CRect 3, CTreeCtrl 39, CButton 4, CMenu 2, afx_msg 17, CFileDialog 2 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ScriptProperties.cpp` | 214 | CWnd 4, CPropertyPage 6, CString 4, CButton 30, afx_msg 11 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `SelectMacrotexture.cpp` | 142 | CWnd 3, CDialog 6, CRect 1, CTreeCtrl 1 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `ShadowOptions.cpp` | 193 | CWnd 7, CDialog 5, CString 1, afx_msg 4 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `SplashScreen.cpp` | 94 | CDialog 3, CString 2, CRect 3, CDC 1, afx_msg 1 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `StdAfx.cpp` | 26 | none | MSVC precompiled-header stub (a comment and an include); wb_core uses CMake PCH. Not in wb_core. | - |
| `TeamBehavior.cpp` | 269 | CWnd 2, CPropertyPage 5, CString 2, CComboBox 8, CButton 18, afx_msg 13 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TeamGeneric.cpp` | 241 | CWnd 2, CPropertyPage 4, CString 1, CComboBox 7, afx_msg 2 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TeamIdentity.cpp` | 646 | CWnd 9, CPropertyPage 6, CString 14, CComboBox 17, CEdit 5, CButton 14, afx_msg 23 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TeamObjectProperties.cpp` | 685 | CWnd 8, CDialog 2, CPropertyPage 4, CString 6, CComboBox 24, CButton 24, afx_msg 16 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TeamReinforcement.cpp` | 190 | CPropertyPage 5, CString 2, CComboBox 14, CButton 12, afx_msg 6 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TerrainMaterial.cpp` | 938 | CWnd 12, CDialog 3, CString 13, CRect 1, CTreeCtrl 1, CButton 13, afx_msg 5, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `TerrainModal.cpp` | 300 | CWnd 4, CDialog 6, CRect 1, CTreeCtrl 1 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `TerrainSwatches.cpp` | 116 | CWnd 2, CRect 3, CDC 2, afx_msg 1 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `TileTool.cpp` | 210 | CPoint 9 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `Tool.cpp` | 151 | CPoint 10 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `WBFrameWnd.cpp` | 230 | CWnd 4, CFrameWnd 7, CRect 2, afx_msg 9, CCmdUI 6 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `WBHeightMap.cpp` | 314 | none | moved to wb_core as is | S5.1 |
| `WBPopupSlider.cpp` | 592 | CWnd 14, CString 1, CPoint 11, CRect 18, CButton 2, afx_msg 7 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `WHeightMapEdit.cpp` | 3456 | CString 3 | in wb_core. Needs WbDocument / WbViewPort; UI calls go through WbShell | S5.3 |
| `WaterOptions.cpp` | 768 | CWnd 7, CDialog 2, CString 2, CComboBox 2, CButton 7, afx_msg 5, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `WaterTool.cpp` | 536 | CPoint 9 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `WaypointOptions.cpp` | 579 | CWnd 17, CDialog 2, CString 6, CComboBox 8, CButton 4, afx_msg 8, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `WaypointTool.cpp` | 211 | CPoint 6 | in wb_core. Needs WbViewPort + WbDocument (type names replaced); option panel statics come from stand-ins (wbcore/include) | S5.2 |
| `WorldBuilder.cpp` | 853 | CDialog 4, CWinApp 10, CFile 2, CString 3, CRect 1, HWND 3, afx_msg 5, CCmdUI 4 | split: tool set to WbApp.cpp, engine start-up to WbApp::init (in wb_core); CWorldBuilderApp stays | S5.4 |
| `WorldBuilderDoc.cpp` | 2792 | CView 14, CDocument 9, CFrameWnd 5, CFile 20, CString 9, CPoint 12, afx_msg 28, CCmdUI 16, COptionsPanel 1 | split: logic moved to WbDocument.cpp (in wb_core); the MFC wrapper CWorldBuilderDoc stays | S5.4 |
| `WorldBuilderView.cpp` | 1083 | CView 3, CPoint 24, CRect 15, CDC 12, afx_msg 12, CCmdUI 6, CScrollBar 4 | Windows-only UI stays; replaced by Qt in S7 | S7 |
| `addplayerdialog.cpp` | 132 | CWnd 2, CDialog 7, CString 1, CComboBox 4, afx_msg 1 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `brushoptions.cpp` | 295 | CWnd 9, CDialog 2, CString 3, afx_msg 3, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `mapobjectprops.cpp` | 3876 | CWnd 32, CDialog 3, CString 42, CComboBox 88, CListBox 14, CEdit 22, CButton 72, afx_msg 42, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `playerlistdlg.cpp` | 890 | CWnd 10, CDialog 7, CString 4, CRect 1, CComboBox 10, CListBox 19, CButton 4, afx_msg 14 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `propedit.cpp` | 176 | CWnd 7, CDialog 5, CString 1, CComboBox 4, CButton 4, afx_msg 6 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `teamsdialog.cpp` | 656 | CWnd 2, CDialog 7, CString 3, CRect 1, CListBox 6, CButton 10, afx_msg 10 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `wbview.cpp` | 1178 | CWnd 2, CView 7, CString 7, CPoint 26, CDC 2, HWND 2, afx_msg 67, CCmdUI 46 | Windows-only UI stays; replaced by Qt in S7 | S7 |
| `wbview3d.cpp` | 3291 | CWnd 1, CPoint 20, CRect 8, CDC 7, afx_msg 60, CCmdUI 48 | Windows-only UI stays; replaced by Qt in S7 | S7 |

## 3. Interfaces S7 and S8 code against

All in `engine/GeneralsMD/Code/Tools/WorldBuilder/include/`, no MFC and no Qt. The MFC classes derive from them, so the
Windows build uses the same code.

| Header | Class | What it is |
|---|---|---|
| `wb_viewport.h` | `WbViewPort` | What a view must offer: pick (`viewToDocCoords`, `docToViewCoords`, `viewToDocCoordZ`, `picked3dObjectInView`, `pickedBuildObjectInView`, `picked`, `getPickPixels`, `GetPickConstraint`, `snapPoint`), redraw (`invalidateView`, `updateNow`, `invalObjectInView`, `invalidateCellInView`, `updateHeightMapInView`, `adjustDocSize`), camera (`setCenterInView`, `scrollInView`, `setDefaultCamera`, `rotateCamera`, `pitchCamera`, `isDoingPitch`), cursor and mouse (`setViewCursor`, `captureMouse`, `getActualWinSize`), feedback (`doRectFeedback`, `doRulerFeedback`, `rulerFeedbackInfo`, `doLightFeedback`), display flags, and the 3D scene hooks with no-op defaults (`resetRenderObjects`, `setObjTracking`, `removeFenceListObjects`, `updateFenceListObjects`, `invalBuildListItemInView`, `getDrawObject`, `getBestModelName`, `getShowMapBoundaryFeedback`). `WbView` (MFC) derives from it. |
| `wb_document.h` | `WbDocument` | The map: height map, undo list (`AddAndDoUndoable`, `undo`, `redo`, `canUndo`, `canRedo`), waypoint links, boundaries, cell/coordinate conversion, view notification (`addViewPort`, `setViewPort3D`, `getViews`), `newMap`, `loadMap`, `saveMap`, `autoSave`, `validate`, and the active document (`setActiveDoc`; tools, `MapPreview` and `DrawObject` ask `WbDocument::GetActiveDoc()`). `WbByteSink` receives the saved bytes. `CWorldBuilderDoc` (MFC) derives from `CDocument` and `WbDocument`. |
| `wb_app.h` | `WbApp` | The 25 tools and the active tool (`selectPointerTool`, `setActiveTool`, `updateCurTool`, `findTool`), the paste list, and `init()` / `shutdown()`: engine start-up of `InitInstance` without MFC (file systems, `GEN_ZH_PATH` and `GEN_MOD*` through `WbPaths`, the settings file through `WbSettings`, INI data, subsystems). `WbApp()` returns the instance. `CWorldBuilderApp` (MFC) derives from `CWinApp` and `WbApp`. |
| `wb_shell.h` | `WbShell` | What the logic asks of the window: `showOptionsDialog(IDD_*)`, `setMessageText`, `setToolCursor(IDC_*)`, `pickTerrainTexture`, `replaceMissingUnit`. All have defaults, so wb_core runs with no shell. Install with `WbShell::set()`. |

What the Qt shell has to do at start-up, in order: `WbApp app; app.init();` then create a `WbDocument`, call
`WbDocument::setActiveDoc(&doc)`, `doc.addViewPort(view)` and `doc.setViewPort3D(view3d)` for the viewport, `WbShell::set(&shell)`,
then `doc.newMap(...)` or `doc.loadMap(path)` followed by `doc.centerViewsOnMap(view3d)`. Tools get `WbViewPort*` and `WbDocument*` in
`mouseDown/mouseMoved/mouseUp`. `wb_core_linkcheck` with `WB_CORE_SMOKE=<map path>` does the headless part of that
sequence (`init`, `newMap`, `saveMap`, `loadMap`, `shutdown`).

Things the viewport (S7) must provide because wb_core reads them as globals:

* `TheTerrainRenderObject` (the terrain height map render object): `GroveTool.cpp` (`localIsUnderwater`, now null safe), the map preview and
  the grove and tile tools. Without it the preview reports no water.
* `TheW3DShadowManager`: `WorldHeightMapEdit::saveToFile` writes its color (null safe now, writes the default `0x7fa0a0a0`).
* The 3D scene hooks of `WbViewPort` (last group above).

### Tools that still need the 3D view directly

They use the 3D scene hooks of `WbViewPort` (so they compile and link, and do nothing visible until S7 implements the hooks):

| Tool or file | 3D calls |
|---|---|
| `BorderTool` | `getShowMapBoundaryFeedback` |
| `BuildListTool` | `resetRenderObjects`, `invalObjectInView`, `setObjTracking`, `invalBuildListItemInView`; also its pick panel is a stub until S10 |
| `FenceTool` | `setObjTracking`, `removeFenceListObjects`, `updateFenceListObjects` |
| `MeshMoldTool` | `getDrawObject` (the mesh preview) |
| `ObjectTool`, `PointerTool` | `setObjTracking` |
| `CUndoable.cpp` | `resetRenderObjects`, `invalObjectInView` |
| `ObjectPreview.cpp` | `getBestModelName`, and a D3D8 render target (the engine's Vulkan layer on Linux) |
| `DrawObject.cpp` | `getActualWinSize`, `invalidateView` |

The other 17 tool files (Brush, Tile, Feather, AutoEdgeOut, FloodFill, Mound, Eyedropper, BlendEdge, Grove, HandScroll, Road, Waypoint, Polygon,
Water, Ramp, Scorch, Ruler) use only the terrain pick, snap and redraw part.

## 4. Stand-ins (`wbcore/include`, first on the include path of wb_core only)

The tools and the document call the static interface of the MFC option panels (`BrushOptions::setWidth`, `TerrainMaterial::getFgTexClass`,
`WaypointOptions::update`, ...) and `CMainFrame::GetMainFrame()->showOptionsDialog`. wb_core has headers with the same names that declare
only what wb_core uses (`wb_core_ui.h`) and `wbcore/src/wb_core_ui.cpp` defines them. They hold the state without a window. The MFC build never
sees these files. `CWorldBuilderDoc`, `WbView`, `WbView3d` are `typedef`s to `WbDocument` / `WbViewPort` there, for the bridges.

Stand-ins and what takes them over: `BrushOptions FeatherOptions MoundOptions RulerOptions ScorchOptions WaterOptions MeshMoldOptions
TerrainMaterial BlendMaterial RampOptions` (S9), `ObjectOptions MapObjectProps BuildList LayersList GroveOptions PickUnitDialog` (S10),
`WaypointOptions RoadOptions FenceOptions LightOptions` (S11). `ObjectOptions::getObjectNamed` and `duplicateCurMapObjectForPlace` return null
and `LayersList` does nothing until S10 brings the object catalog, so the object tool cannot place objects and a loaded map gets no layer list.

## 5. Bridges (`src/WBQt*Bridge*.cpp`, 41 files)

Compiled with `RTS_HAS_QT` into wb_core: **`WBQtScorchBridge`, `WBQtTerrainModalBridge`**. For the other 39 the compile was tried; the first
blocker is listed. Three kinds: the file is the MFC half of a panel (it defines `qt*` members of an MFC dialog class, so the panel state has to move
to core first); it needs something the import (patch 0138) did not bring (a header or a member that exists only in contraZH's tree); or it
needs an MFC dialog class.

| Bridge | First blocker | Takes it |
|---|---|---|
| `AnimScrub` | `WbView3d::getObjectAnimationInfo` (3D view) | S7 |
| `BlendMaterial` | `qtSet*` members of `BlendMaterial` | S9 |
| `Brush`, `Feather`, `Mound` | `toggleMirror` etc. of the tools: contraZH mirror feature not imported | S9 |
| `BuildList` | `qt*` members of `BuildList` | S10 |
| `Camera`, `GlobalLight` | `CameraOptions` / `GlobalLightOptions` MFC dialogs (`WBPopupSlider.h`) | S13 |
| `Chrome` | `afxadv.h`; `CMainFrame` chrome | S8 |
| `CondAct`, `Param`, `Script`, `ScriptEdit`, `Teams`, `PlayerList` | MFC dialogs (`EditParameter.h`, `ScriptDialog.h`, `teamsdialog.h`, `CButtonShowColor.h`) | S12 |
| `EntityFinder` | `DialogFont.h` not imported; `CMainFrame` | S10 |
| `Fence`, `Road`, `Waypoint` | `qt*` members of `FenceOptions` / `RoadOptions` / `WaypointOptions` | S11 |
| `Grove` | `qt*` members of `GroveOptions` | S10 |
| `HQPreview` | `WbView3d::TopViewCapture` (3D view) | S13 |
| `Host` | `OptionsPanel.h` (MFC `COptionsPanel`), `CMainFrame` | S8 |
| `Layers` | `qt*` members of `LayersList` | S10 |
| `MapFile` | `OpenMap.h` (MFC dialog) | S8 |
| `MapGen` | `MapGen/WBMapGenSettings.h` not imported | S13 |
| `MapIniEditor`, `MiscModals` | MFC dialogs (`EditParameter.h`, `ExportScriptsOptions.h`) | S13 |
| `MeshMold`, `Water` | `qt*` members of `MeshMoldOptions` / `WaterOptions` | S9 |
| `Object`, `ObjectProps` | `qt*` members of `ObjectOptions` / `MapObjectProps` | S10 |
| `PickUnit` | `WBMapIni_IsPhantomTemplate` not imported | S10 |
| `Ramp` | `RampOptions::setRampWidthExternal` (not imported) | S9 |
| `Ruler` | `RulerTool::setUseMeters` (not imported) | S11 |
| `Stochastic`, `TerrainMaterial`, `Wave` | `StochasticTool.h`, `TerrainBrushes.h`, `WaveEditorTool.h` not imported | S9 |
| `TracingOverlay` | `TracingOverlayOptions.h` not imported | S13 |
| `WaterTuning` | `WaterTransparencySetting::m_isWater` not in our engine base | S13 |

## 6. Defects in the import (patch 0138) found on the way

These are in the Windows reference configuration `RTS_ENABLE_WORLDBUILDER_QT` (`RTS_HAS_QT`) and were not caused by S5. That configuration cannot
compile as it is; nobody has built it (the CI job `editor-windows-qt5` is unverified).

* `include/AutoEdgeOutTool.h` and `src/TileTool.cpp`: Qt blocks pasted outside the class / function. S5 fixes both (the first by removing the
  block, which named members the class does not have; the second by moving it inside `activate()`).
* `src/WorldBuilderDoc.cpp`: `enum DIRECTION` has an `#include` block inside it, and `#ifdef RTS_HAS_QT` fragments sit after the last function
  (`WBQtMapIniReport_*`, `WBQtMessageBox_Show`). Not touched.
* `src/BuildListTool.cpp`: uses `wbQtShowPickPanel`, `s_qtPickPanel`, `getPickedBuilding`, `WBQtBuildPickPanel_*`; none is declared anywhere.
* `src/ObjectPreview.cpp`: calls `generatePreview(tt, width)`; our base has `generatePreview(tt)`.
* Missing tool features that the bridges call: mirror editing (`BrushTool`, `FeatherTool`, `MoundTool`, `AutoEdgeOutTool`, `RampTool`, `BigTileTool`), `RulerTool::setUseMeters`,
  `RampOptions::setRampWidthExternal`, `StochasticTool`, `WaveEditorTool`, `TerrainBrushes`, `TracingOverlayOptions`, `MapGen/WBMapGenSettings`, `DialogFont`,
  `WBMapIni_IsPhantomTemplate`.

Because of the first and third items wb_core does not define `RTS_HAS_QT` (only the two joined bridges are compiled with it).

## 7. Verification

* `cmake --preset linux-x64-editor -DCMAKE_DISABLE_FIND_PACKAGE_ZLIB=ON` then `cmake --build engine/build/linux-x64-editor --target wb_core z_generals`:
  builds. `z_generals` was not changed.
* `--target wb_core_linkcheck` links all of wb_core with the libraries `z_generals` uses: no undefined symbols; `ldd` shows only X11, freetype and
  system libraries; `nm` shows no MFC (the `Afx*` symbols are the `mfc_lite.h` shim).
* `WB_CORE_SMOKE=/path/Maps/x/x.map GEN_ZH_PATH=<game> GEN_USER_DATA=<dir>/ wb_core_linkcheck`, no display: `WbApp::init` runs against the real game
  files, a 40x40 map is created, saved (900 byte `.map` and a `.tga` preview), loaded back (60x60 with border) and the engine shuts down; exit 0.
* The MFC headers (`wbview.h`, `WorldBuilderDoc.h`, `WorldBuilder.h`, `wb_*.h`) were syntax checked with a hand made MFC look-alike
  (`/tmp` only): `WbView`, `CWorldBuilderDoc` and `CWorldBuilderApp` stay concrete and implement the interfaces.
* **Not verified: the Windows MFC build.** No MSVC or MinGW here. The MFC side of this patch (`WorldBuilderDoc.cpp`, `WorldBuilder.cpp`, `WorldBuilder.h`,
  `WorldBuilderDoc.h`, `wbview.h`, `wbview3d.h`, the CMake list) is compiled by CI only.
