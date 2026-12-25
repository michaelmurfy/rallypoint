# S5 inventory: what goes into `wb_core`

Step S5 of `PLAN.md` (brief `briefs/S5.md`). Counts are from the tree after `sh patches/apply.sh` (0138 to 0142 applied),
`engine/GeneralsMD/Code/Tools/WorldBuilder/{src,include}`. "MFC types" counts tokens in the `.cpp` and its same-named `.h`.
Decisions are made per file; the Step column says which milestone or later plan step acts on it.

Decisions:

* **as is**: compiles in `wb_core` with no source change besides `StdAfx.h` switching to `mfc_lite.h` (`RTS_WB_QT_ONLY`).
* **needs WbViewPort / WbDocument**: the logic is engine-facing but names `WbView*`, `CWorldBuilderDoc*` or `CMainFrame`.
  Those names are replaced by the interfaces `WbViewPort` (`include/wb_viewport.h`), `WbDocument` and `WbShell`, and the
  MFC classes derive from the interfaces so the Windows build keeps compiling.
* **Windows-only UI stays**: derives MFC UI classes. Not in `wb_core`. Under `RTS_WB_QT_ONLY` it is not built; the Qt step named
  in the last column replaces it.

## 1. Build

`cmake --preset linux-x64-editor -DCMAKE_DISABLE_FIND_PACKAGE_ZLIB=ON` (preset inherits `linux-x64`, sets `RTS_BUILD_WORLDBUILDER=ON`
and `RTS_WB_QT_ONLY=ON`). With the option on, `WorldBuilder/CMakeLists.txt` includes `wb_core.cmake` and returns before it
defines `z_worldbuilder`; with it off nothing changes. `wb_core` links `wb_platform z_gameengine z_gameenginedevice d3d8lib`.

## 2. Source files

| File | Lines | MFC types (src + include) | Decision | Step |
|---|---|---|---|---|
| `AutoEdgeOutTool.cpp` | 78 | CPoint 3 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `BaseBuildProps.cpp` | 127 | CWnd 5, CDialog 5, CString 1, CComboBox 5, CButton 4 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `BlendEdgeTool.cpp` | 91 | CPoint 5 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `BlendMaterial.cpp` | 283 | CWnd 3, CDialog 3, CString 1, CRect 1, CTreeCtrl 1, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `BorderTool.cpp` | 173 | CPoint 6 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `BrushTool.cpp` | 203 | CPoint 7 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `BuildList.cpp` | 841 | CWnd 7, CDialog 2, CString 5, CComboBox 14, CListBox 22, CButton 4, afx_msg 13, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `BuildListTool.cpp` | 320 | CPoint 7, CRect 1 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `CButtonShowColor.cpp` | 76 | CRect 1, CButton 2, afx_msg 1 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `CFixTeamOwnerDialog.cpp` | 105 | CWnd 3, CDialog 4, CString 1, CListBox 4, afx_msg 1 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `CUndoable.cpp` | 1445 | CString 1 | engine-facing helper: WbDocument / WbViewPort, no UI | S5.3 |
| `CameraOptions.cpp` | 429 | CWnd 6, CDialog 7, CString 3, CRect 1, afx_msg 6 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `CellWidth.cpp` | 83 | CWnd 4, CDialog 6, CString 2 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `ContourOptions.cpp` | 160 | CWnd 3, CDialog 5, CString 1, CRect 1, CSliderCtrl 3, CButton 4, afx_msg 2, CScrollBar 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `DrawObject.cpp` | 2510 | CPoint 4 | engine-facing helper: WbDocument / WbViewPort, no UI | S5.3 |
| `EditAction.cpp` | 453 | CWnd 3, CDialog 6, CString 1, CRect 1, CDC 1, CTreeCtrl 4, afx_msg 2 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditCondition.cpp` | 475 | CWnd 3, CDialog 6, CString 2, CRect 1, CDC 1, CComboBox 2, CTreeCtrl 6, afx_msg 2 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditCoordParameter.cpp` | 120 | CWnd 2, CDialog 7, CString 2, CEdit 12 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditGroup.cpp` | 84 | CWnd 2, CDialog 6, CString 1, CEdit 2, CButton 6 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditObjectParameter.cpp` | 286 | CWnd 3, CDialog 8, CRect 1, CTreeCtrl 1 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EditParameter.cpp` | 2397 | CWnd 3, CDialog 7, CString 8, CComboBox 82, CEdit 6, CButton 2, afx_msg 3 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ExportScriptsOptions.cpp` | 98 | CWnd 2, CDialog 6, CButton 13 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `EyedropperTool.cpp` | 74 | CPoint 3 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `FeatherOptions.cpp` | 248 | CWnd 7, CDialog 2, CString 4, afx_msg 1, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `FeatherTool.cpp` | 248 | CPoint 7 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `FenceOptions.cpp` | 418 | CWnd 5, CDialog 3, CString 3, CRect 1, CTreeCtrl 1, afx_msg 1, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `FenceTool.cpp` | 216 | CPoint 7 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `FloodFillTool.cpp` | 120 | CPoint 3 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `GlobalLightOptions.cpp` | 1198 | CWnd 8, CDialog 7, CString 4, CRect 2, CButton 2, afx_msg 11 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `GroveOptions.cpp` | 813 | CWnd 12, CDialog 1, CString 5, CComboBox 48, CButton 16, afx_msg 4, COptionsPanel 1 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `GroveTool.cpp` | 432 | CPoint 16, CRect 2 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `HandScrollTool.cpp` | 142 | CPoint 8 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `ImpassableOptions.cpp` | 111 | CWnd 4, CDialog 4, CString 1, afx_msg 2 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `LayersList.cpp` | 1754 | CWnd 2, CDialog 4, CString 4, CPoint 2, CRect 1, CTreeCtrl 25, CMenu 7, afx_msg 10 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `LightOptions.cpp` | 214 | CWnd 4, CDialog 2, CString 1, afx_msg 1, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `MainFrm.cpp` | 594 | CWnd 4, CView 1, CDocument 1, CFrameWnd 10, CPoint 2, CRect 8, HWND 3, afx_msg 12, CCmdUI 3, CToolBar 2, COptionsPanel 1 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `MapPreview.cpp` | 431 | CString 5 | engine-facing helper: WbDocument / WbViewPort, no UI | S5.3 |
| `MapSettings.cpp` | 166 | CWnd 2, CDialog 7, CComboBox 12, CEdit 4, afx_msg 4 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `MeshMoldOptions.cpp` | 387 | CWnd 10, CString 1, CRect 1, CTreeCtrl 1, CButton 4, afx_msg 8, COptionsPanel 5 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `MeshMoldTool.cpp` | 276 | CPoint 7 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `MoundOptions.cpp` | 294 | CWnd 9, CDialog 2, CString 3, afx_msg 3, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `MoundTool.cpp` | 248 | CPoint 7 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `MyToolbar.cpp` | 105 | CWnd 1, CRect 1, CSliderCtrl 1, afx_msg 1, CDialogBar 3, CScrollBar 2 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `NewHeightMap.cpp` | 227 | CWnd 4, CDialog 7, CString 2, CButton 23 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `ObjectOptions.cpp` | 893 | CWnd 6, CDialog 3, CString 2, CRect 1, CComboBox 4, CTreeCtrl 1, afx_msg 3, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `ObjectPreview.cpp` | 330 | CWnd 2, CRect 2, CDC 2, afx_msg 1 | engine-facing helper: WbDocument / WbViewPort, no UI | S5.3 |
| `ObjectTool.cpp` | 170 | CString 1, CPoint 7 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `OpenMap.cpp` | 174 | CWnd 3, CDialog 6, CString 7, CListBox 4, CButton 4, afx_msg 4 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `OptionsPanel.cpp` | 110 | CWnd 2, CDialog 5, CRect 1, afx_msg 5, CCmdUI 4, COptionsPanel 21 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `PickUnitDialog.cpp` | 407 | CWnd 9, CDialog 9, CString 1, CRect 2, CTreeCtrl 1, afx_msg 1 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `PointerTool.cpp` | 553 | CPoint 8, CRect 2 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `PolygonTool.cpp` | 470 | CPoint 15 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `RampOptions.cpp` | 87 | CWnd 3, CString 1, afx_msg 2, COptionsPanel 3 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `RampTool.cpp` | 187 | CPoint 6 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `RoadOptions.cpp` | 835 | CWnd 5, CDialog 3, CRect 1, CTreeCtrl 1, CButton 7, afx_msg 5, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `RoadTool.cpp` | 344 | CPoint 6 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `RulerOptions.cpp` | 132 | CWnd 7, CDialog 2, CString 1, afx_msg 2, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `RulerTool.cpp` | 187 | CString 1, CPoint 4 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `SaveMap.cpp` | 212 | CWnd 4, CDialog 8, CFile 1, CString 4, CListBox 4, CEdit 2, CButton 4, afx_msg 4 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `ScorchOptions.cpp` | 311 | CWnd 5, CDialog 3, CString 4, CComboBox 6, afx_msg 2, COptionsPanel 1 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `ScorchTool.cpp` | 149 | CPoint 6 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `ScriptActionsFalse.cpp` | 277 | CWnd 3, CPropertyPage 6, CString 1, CListBox 6, afx_msg 9 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ScriptActionsTrue.cpp` | 277 | CWnd 3, CPropertyPage 6, CString 1, CListBox 6, afx_msg 9 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ScriptConditions.cpp` | 444 | CWnd 3, CPropertyPage 6, CString 1, CListBox 10, afx_msg 10 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ScriptDialog.cpp` | 2225 | CWnd 5, CDialog 10, CFile 7, CString 3, CPoint 6, CRect 3, CTreeCtrl 39, CButton 4, CMenu 2, afx_msg 17, CFileDialog 2 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `ScriptProperties.cpp` | 214 | CWnd 4, CPropertyPage 6, CString 4, CButton 30, afx_msg 11 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `SelectMacrotexture.cpp` | 142 | CWnd 3, CDialog 6, CRect 1, CTreeCtrl 1 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `ShadowOptions.cpp` | 193 | CWnd 7, CDialog 5, CString 1, afx_msg 4 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `SplashScreen.cpp` | 94 | CDialog 3, CString 2, CRect 3, CDC 1, afx_msg 1 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `StdAfx.cpp` | 26 | none | as is | S5.1 |
| `TeamBehavior.cpp` | 269 | CWnd 2, CPropertyPage 5, CString 2, CComboBox 8, CButton 18, afx_msg 13 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TeamGeneric.cpp` | 241 | CWnd 2, CPropertyPage 4, CString 1, CComboBox 7, afx_msg 2 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TeamIdentity.cpp` | 646 | CWnd 9, CPropertyPage 6, CString 14, CComboBox 17, CEdit 5, CButton 14, afx_msg 23 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TeamObjectProperties.cpp` | 685 | CWnd 8, CDialog 2, CPropertyPage 4, CString 6, CComboBox 24, CButton 24, afx_msg 16 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TeamReinforcement.cpp` | 190 | CPropertyPage 5, CString 2, CComboBox 14, CButton 12, afx_msg 6 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `TerrainMaterial.cpp` | 938 | CWnd 12, CDialog 3, CString 13, CRect 1, CTreeCtrl 1, CButton 13, afx_msg 5, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `TerrainModal.cpp` | 300 | CWnd 4, CDialog 6, CRect 1, CTreeCtrl 1 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `TerrainSwatches.cpp` | 116 | CWnd 2, CRect 3, CDC 2, afx_msg 1 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `TileTool.cpp` | 210 | CPoint 9 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `Tool.cpp` | 151 | CPoint 10 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `WBFrameWnd.cpp` | 230 | CWnd 4, CFrameWnd 7, CRect 2, afx_msg 9, CCmdUI 6 | Windows-only UI stays; replaced by Qt in S8 | S8 |
| `WBHeightMap.cpp` | 314 | none | as is | S5.1 |
| `WBPopupSlider.cpp` | 592 | CWnd 14, CString 1, CPoint 11, CRect 18, CButton 2, afx_msg 7 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `WHeightMapEdit.cpp` | 3456 | CString 3 | engine-facing helper: WbDocument / WbViewPort, no UI | S5.3 |
| `WaterOptions.cpp` | 768 | CWnd 7, CDialog 2, CString 2, CComboBox 2, CButton 7, afx_msg 5, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `WaterTool.cpp` | 536 | CPoint 9 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `WaypointOptions.cpp` | 579 | CWnd 17, CDialog 2, CString 6, CComboBox 8, CButton 4, afx_msg 8, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S11 | S11 |
| `WaypointTool.cpp` | 211 | CPoint 6 | needs WbViewPort + WbDocument; option state through stand-ins | S5.2 |
| `WorldBuilder.cpp` | 853 | CDialog 4, CWinApp 10, CFile 2, CString 3, CRect 1, HWND 3, afx_msg 5, CCmdUI 4 | WbApp::init (core); CWorldBuilderApp stays | S5.4 |
| `WorldBuilderDoc.cpp` | 2792 | CView 14, CDocument 9, CFrameWnd 5, CFile 20, CString 9, CPoint 12, afx_msg 28, CCmdUI 16, COptionsPanel 1 | split: WbDocument (core) + CWorldBuilderDoc (MFC wrapper) | S5.4 |
| `WorldBuilderView.cpp` | 1083 | CView 3, CPoint 24, CRect 15, CDC 12, afx_msg 12, CCmdUI 6, CScrollBar 4 | Windows-only UI stays; replaced by Qt in S7 | S7 |
| `addplayerdialog.cpp` | 132 | CWnd 2, CDialog 7, CString 1, CComboBox 4, afx_msg 1 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `brushoptions.cpp` | 295 | CWnd 9, CDialog 2, CString 3, afx_msg 3, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S9 | S9 |
| `mapobjectprops.cpp` | 3876 | CWnd 32, CDialog 3, CString 42, CComboBox 88, CListBox 14, CEdit 22, CButton 72, afx_msg 42, COptionsPanel 2 | Windows-only UI stays; replaced by Qt in S10 | S10 |
| `playerlistdlg.cpp` | 890 | CWnd 10, CDialog 7, CString 4, CRect 1, CComboBox 10, CListBox 19, CButton 4, afx_msg 14 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `propedit.cpp` | 176 | CWnd 7, CDialog 5, CString 1, CComboBox 4, CButton 4, afx_msg 6 | Windows-only UI stays; replaced by Qt in S13 | S13 |
| `teamsdialog.cpp` | 656 | CWnd 2, CDialog 7, CString 3, CRect 1, CListBox 6, CButton 10, afx_msg 10 | Windows-only UI stays; replaced by Qt in S12 | S12 |
| `wbview.cpp` | 1178 | CWnd 2, CView 7, CString 7, CPoint 26, CDC 2, HWND 2, afx_msg 67, CCmdUI 46 | Windows-only UI stays; replaced by Qt in S7 | S7 |
| `wbview3d.cpp` | 3291 | CWnd 1, CPoint 20, CRect 8, CDC 7, afx_msg 60, CCmdUI 48 | Windows-only UI stays; replaced by Qt in S7 | S7 |

## 3. Bridges (`src/WBQt*Bridge*.cpp`, 41 files)

Coupling per file (token counts; to be classified in S5.5):

```
WBQtAnimScrubBridge.cpp 134 | CWorldBuilderDoc 4, GetActive3DView 4, WbView3d 5
WBQtBlendMaterialBridge.cpp 93 | 
WBQtBrushBridge.cpp 30 | 
WBQtBuildListBridge.cpp 73 | AfxGetMainWnd 2, HWND 1
WBQtCameraBridge.cpp 48 | CameraOptions:: 7
WBQtChromeBridge.cpp 383 | AfxGetApp 2, CMainFrame 24, CString 6, CWorldBuilderDoc 2
WBQtCondActBridge.cpp 391 | AfxGetApp 6, CString 1, GetActiveWindow 1, ScriptDialog 1
WBQtEntityFinderBridge.cpp 385 | AfxGetApp 8, CAboutDlg 3, CMainFrame 2, CString 5, CWorldBuilderDoc 3, GetActive3DView 1, GetActiveDoc 1, WbView3d 1
WBQtFeatherBridge.cpp 35 | 
WBQtFenceBridge.cpp 294 | CString 1, CWnd 1, FenceOptions:: 24, ObjectOptions:: 3
WBQtGlobalLightBridge.cpp 80 | GlobalLightOptions:: 14
WBQtGroveBridge.cpp 171 | GroveOptions:: 1
WBQtHQPreviewBridge.cpp 377 | AfxGetApp 4, CString 5, WbView3d 5
WBQtHostBridge.cpp 238 | AfxGetApp 20, CMainFrame 1, COptionsPanel 1, CString 8, CWorldBuilderDoc 2, GetActive3DView 2, WbView3d 2
WBQtLayersBridge.cpp 86 | 
WBQtMapFileBridge.cpp 1227 | AfxGetApp 3, AfxMessageBox 6, CFile 5, CString 35, FindFirstFile 3
WBQtMapGenBridge.cpp 68 | CWorldBuilderDoc 2, GetActiveDoc 1
WBQtMapIniEditorBridge.cpp 622 | AfxGetApp 4, CString 2, CWorldBuilderDoc 2, GetActiveDoc 1
WBQtMeshMoldBridge.cpp 323 | CWorldBuilderDoc 1, GetActiveDoc 1, MeshMoldOptions:: 31
WBQtMiscModalsBridge.cpp 416 | CString 1, CWorldBuilderDoc 1, ExportScriptsOptions:: 3, GetActive3DView 1, ImpassableOptions:: 2, ScriptDialog 1, ShadowOptions:: 1, WbView3d 2
WBQtMoundBridge.cpp 30 | 
WBQtObjectBridge.cpp 574 | AfxGetApp 17, CString 2, CWnd 4, ObjectOptions:: 25, WbView3d 1
WBQtObjectPropsBridge.cpp 1802 | CString 1, CWorldBuilderDoc 42, GetActiveDoc 21
WBQtParamBridge.cpp 939 | AfxGetMainWnd 2, CComboBox 11, CRect 1, CString 6
WBQtPickUnitBridge.cpp 384 | AfxGetApp 2, CWorldBuilderDoc 3, GetActive3DView 1, GetActiveDoc 1, WbView3d 1
WBQtPlayerListBridge.cpp 1116 | AfxMessageBox 2, CString 1, CWorldBuilderDoc 4, GetActiveDoc 2, PlayerListDlg 108
WBQtRampBridge.cpp 52 | 
WBQtRoadBridge.cpp 210 | AfxGetApp 2, CString 2, RoadOptions:: 14
WBQtRulerBridge.cpp 35 | CWorldBuilderDoc 2, GetActiveDoc 1
WBQtScorchBridge.cpp 76 | ScorchOptions:: 5
WBQtScriptBridge.cpp 1628 | AfxGetApp 22, AfxGetMainWnd 4, AfxMessageBox 14, CMainFrame 4, CString 4, CWorldBuilderDoc 3, GetActive3DView 1, GetActiveDoc 1, ScriptDialog 114, WbView3d 2
WBQtScriptEditBridge.cpp 1161 | AfxGetApp 4, AfxMessageBox 1, CString 3, GetActiveWindow 1, HWND 2, ScriptConditionsDlg 10, ScriptDialog 10
WBQtStochasticBridge.cpp 23 | 
WBQtTeamsBridge.cpp 2317 | AfxGetApp 2, AfxGetMainWnd 1, AfxMessageBox 12, CComboBox 1, CFile 7, CString 5, CWorldBuilderDoc 4, GetActiveDoc 2
WBQtTerrainMaterialBridge.cpp 761 | CWorldBuilderDoc 6, GetActive3DView 1, GetActiveDoc 3, WbView3d 1
WBQtTerrainModalBridge.cpp 173 | CWorldBuilderDoc 2, GetActiveDoc 1
WBQtTracingOverlayBridge.cpp 74 | AfxGetApp 2, TracingOverlayOptions:: 4
WBQtWaterBridge.cpp 167 | WaterOptions:: 13, WaypointOptions:: 2
WBQtWaterTuningBridge.cpp 950 | CWorldBuilderDoc 6, GetActive3DView 4, GetActiveDoc 1, WbView3d 4
WBQtWaveBridge.cpp 208 | CWorldBuilderDoc 5, GetActive3DView 3, GetActiveDoc 2, WaveEditorOptions:: 1, WbView3d 3
WBQtWaypointBridge.cpp 376 | AfxMessageBox 1, CWorldBuilderDoc 6, GetActiveDoc 3, WaypointOptions:: 16
```
