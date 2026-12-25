# Terms report: reusing the contraZH Qt WorldBuilder in Rallypoint

Reviewer note: this is an engineering review, not legal advice. Items marked **UNVERIFIED** were not checked against a primary source. Items marked **DECISION** need a human or a lawyer.

Reviewed: `/tmp/contrazh` (shallow clone of https://github.com/triatomic/contraZH, HEAD `47b7fb8d5cf8be191f5665cbd1896912ebbc307f`, one commit, one author "triatomic") against `/home/simeon/repos/rallypoint`.

## Overall rating: AMBER

- The code is GPL-3 with EA's Section 7 terms, the same license as `engine/`. Reuse is permitted and our repo already carries the right license text and disclaimer (GREEN on that point).
- AMBER because:
  1. The 157 Qt `.cpp`/`.h` files under `qt/` and 40 of 41 `src/WBQt*Bridge*.cpp` files have **no copyright or license header**. The authors are only identifiable from UI strings and the changelog, and no one has stated a license for their own contribution. The repo-level GPL-3 almost certainly governs, but ask (see the issue text below).
  2. Shipping Qt 5.15.2 (LGPLv3) in a Windows release adds notice and source-offer duties that our release workflow does not handle for Qt today. Static Qt adds a relinking duty.
  3. Some bundled art was altered from EA's and has no stated provenance (`res/*.bmp`, `res/*.ico`, `WB_CommunityLogo.bmp`), and the UI carries third-party branding and a Discord link.
- Nothing found is RED: no incompatible license, no bundled EA game assets, no proprietary code.

## 1. LICENSE.md and EA's additional terms

Source: `/tmp/contrazh/LICENSE.md` (637 lines). Lines 1 to 600 are GPL-3.0. Lines 601 to 637 are the "ADDITIONAL TERMS per GNU GPL Section 7".

`diff /tmp/contrazh/LICENSE.md engine/LICENSE.md` shows **no differences**. Rallypoint already ships EA's exact text in `engine/LICENSE.md` and `patches/LICENSE.md`.

What the additional terms require:

| Term | Effect on a derivative or distributed binary |
|---|---|
| No trademark or publicity rights | Do not use "Command & Conquer" or other EA marks to name or promote a modification. Do not claim affiliation with EA. |
| "Any propagation or conveyance ... must include this copyright notice and these terms." | Every source or binary conveyance must carry the notice and the terms. |
| Indemnity | If you convey the program and take on contractual liability to recipients (for example a paid support or warranty promise), you indemnify EA for it. |
| No misrepresentation of origin | Modified versions must be marked as modified and not presented as the original. |
| Disclaimer | EA's "as is" disclaimer supplements GPL sections 15 and 16. |

Does Rallypoint already comply?

- Source side: yes. `engine/LICENSE.md` is verbatim, `patches/LICENSE.md` says patches are GPL not MIT, and `README.md` lines 325 to 345 say "GPL-3.0 with EA's additional terms" and "Not endorsed by or affiliated with Electronic Arts."
- Binary side: **not verifiable from `release.yml`**. I found no step that copies `engine/LICENSE.md` into the Windows engine bundle (`grep` for LICENSE only hits `ra2/native/LICENSE`, lines 489, 577, 659). `launcher/src-tauri/tauri.conf.json` bundles resources `engine`, `ra2engine`, `ra2-mappacks` and has no license field. Whether `engine/LICENSE.md` ends up inside the installer is UNVERIFIED. If it does not, "propagation or conveyance must include this notice" is a gap today, for the existing engine as well as the editor. **DECISION/TODO**: add the license files to the bundle.
- Product name: the contraZH editor is named "Community Worldbuilder V4.1.2qt_b" (`qt/panels/WBQtEntityFinderDialog.ui:14`) and its output is `WorldBuilderZH_Qt_D3D9.exe`. "WorldBuilder" is EA's tool name, not a mark in the notice, but keep the "not endorsed by EA" line next to the editor.
- The indemnity term applies if Rallypoint ever offers a warranty or paid support. Rallypoint is free and the README says nothing about warranty. No action beyond keeping it that way. **DECISION** if that changes.

## 2. Licenses found in the Qt code

### 2.1 `qt/*.cpp`, `qt/*.h`, `qt/panels/*`

- 157 `.cpp`/`.h` files under `qt/` (excluding `3rdparty/`) have no copyright, license or SPDX line in their first 400 bytes. No `Copyright`, `SPDX` or `(c)` hits outside `qt/3rdparty/`. `qt/panels/*.ui` (about 55 files) and `qt/UI_FILES.md` are likewise unlicensed individually.
- `src/WBQt*Bridge*.cpp` (41 files): only `src/WBQtMapGenBridge.cpp` has the EA GPL header ("Copyright 2025 Electronic Arts Inc.", GPL-3 text). That header looks copied from EA files and does not name the actual author.
- `Core/Tools/WorldBuilderMcp/WorldBuilderMcpBridge.{h,cpp}` (170 KB cpp): EA GPL header, "Copyright 2025 Electronic Arts Inc."
- No `TheSuperHackers @` tags in `qt/` (0 files). The convention appears in surrounding engine code (318 files in our `engine/`).
- Result: license is implied by the repository license (GPL-3 + EA terms), not stated per file. See section 4.

### 2.2 `qt/3rdparty/qtwinmigrate` (task brief said LGPL: this is wrong)

- `qt/3rdparty/qtwinmigrate/LICENSE` states: qmfcapp.h/.cpp are vendored verbatim from https://github.com/qtproject/qt-solutions (qtwinmigrate/src); `SPDX-License-Identifier: BSD-3-Clause`; "Copyright (C) 2013 Digia Plc and/or its subsidiary(-ies)"; standard BSD-3 text.
- Each of the six files (`qmfcapp.*`, `qwinhost.*`, `qwinwidget.*`) carries the same two-line header.
- Checked against upstream: https://raw.githubusercontent.com/qtproject/qt-solutions/master/qtwinmigrate/src/qwinhost.cpp starts with the identical `// Copyright (C) 2013 Digia Plc ... // SPDX-License-Identifier: BSD-3-Clause`. So the current upstream is BSD-3, not LGPL. Older Qt Solutions releases were offered under LGPL/commercial; **the files vendored here are BSD-3**.
- I could not fetch an upstream LICENSE file (`.../qtwinmigrate/LICENSE.LGPL` returns 404), so the full upstream file list is UNVERIFIED. The per-file headers are enough to rely on.
- BSD-3 is GPL-3 compatible. Obligations: keep the copyright and conditions in source, and reproduce them in the documentation/materials with binaries (the NOTICE file handles this). Do not use the Digia name to endorse.
- Verbatim claim for `qmfcapp.*` only is in the LICENSE; `qwinhost`/`qwinwidget` may have local edits (contraZH comment in `qt/WBQtBridge.cpp` refers to "vendored qmfcapp/qwinwidget/qwinhost"). Diff against upstream before copying if you want to keep headers accurate. UNVERIFIED.
- `qwinwidget.cpp` uses `Qt5::GuiPrivate` (private Qt API). Not a license matter; it ties the code to Qt 5.15.

### 2.3 MCP bridge and `tools/worldbuilder_mcp`

- Python, no third-party dependencies. `tools/worldbuilder_mcp/README.md` says "dependency-free MCP stdio server". Imports found are standard library only (`argparse, json, os, re, subprocess, tempfile, base64, math, uuid, urllib.parse, dataclasses, pathlib, typing`) and local modules. No `requirements.txt` or `pyproject.toml`.
- The files (`bridge.py`, `features.py`, `server.py`, `__main__.py`, `__init__.py`, `tests/`) have no license header. Same status as section 2.1.
- Hard-coded path in the README: `F:\githubRepos\WorldbuilderZHAdriane\build\...` names the working repo of the other author. Not a license issue.
- Other files in `tools/` (`mcp-call.py`, regression scripts, `w3dview_mcp`) are out of the requested scope.
- The C++ side (`WorldBuilderMcpBridge.cpp`) uses `WM_COPYDATA` on the local machine. No third-party code seen. A full read for pasted snippets was not done (UNVERIFIED).

### 2.4 Bundled images, fonts, icons, themes

- Inside `qt/`: **no** `.png`, `.svg`, `.ttf`, `.qrc` or `.qss` files. The only non-code files are `.ui` XML, `UI_FILES.md` and the qtwinmigrate LICENSE. The theme is code (`WBQtTheme.cpp`, `WBQtComboStyle.cpp`, `WBQtTreeStyle.cpp`).
- `GeneralsMD/Code/Tools/WorldBuilder/res/` (used by the exe, not by `qt/`) differs from our `engine/` copy:
  - Added: `bmp28727.bmp`, `foldersb.bmp`, `ph.bmp`, `Toolbar - Copy.bmp`, `Toolbar_dark.bmp`, `WB_CommunityLogo.bmp`, `WorldBuilder_Old.ico`.
  - Changed: `foldersc.bmp`, `IDI_Hide.ico`, `IDI_Show.ico`, `Toolbar.bmp`, `WorldBuilder.bmp`, `WorldBuilder.ico`, `WorldBuilder.rc`, `resource.h`.
  - Provenance of these is **UNVERIFIED**. They are probably derivatives of EA's GPL-released art or new community art, and no one states a license. `WB_CommunityLogo.bmp` is a branding asset. **Do not copy `res/` without the authors' answer.**
- Stock font: none bundled in `qt/`. The Qt exe will use the Windows system font (not verified in code).
- Other third-party code in the exe, outside `qt/`: `stb_image_write.h` and `stb_image_resize.h` under `Core/GameEngine/Include/GameNetwork/GenOnline/Vendor/stb_image/` (MIT or public domain dual license, per the file tail, lines 1719 to 1740). `QT-BUILD.md` says PNG tracing overlays use `stb_image` (the read side). I did not locate `stb_image.h` itself (UNVERIFIED). OpenAL Soft (LGPL-2.0+) is used by the 64-bit build via vcpkg (`QT-BUILD.md`, "64-bit build"). That is not part of the Qt directory but matters if you port the whole 64-bit editor.
- Hard-coded Discord invite `https://discord.gg/tJ6zyGb` (`qt/panels/WBQtEntityFinderDialog.cpp:495`) and a window title "Adriane [ Deathscythe ] & Triatomic | Community Worldbuilder V4.1.2qt_b" (`WBQtEntityFinderDialog.ui:14`). Not a license problem, but you would be advertising another community's branding. Replace or keep with credit by decision.

## 3. Qt 5.15.2 and Rallypoint

Facts about Qt licensing below come from general knowledge of Qt's published terms, not fetched in this review: **UNVERIFIED** against https://www.qt.io/licensing and https://doc.qt.io/qt-5/licenses-used-in-qt.html. Verify before relying on them.

- Qt Widgets, Core and Gui (Qt Base) in 5.15 are offered as LGPLv3, GPLv2/GPLv3, or commercial. Some add-on modules are GPL-only or commercial (not used here: the CMake file links `Qt5::Widgets` and `Qt5::GuiPrivate` only).
- **LGPLv3**: you may link and distribute without opening your own code, as long as you:
  - ship the LGPLv3 text (and GPLv3, which LGPLv3 references) and a notice that the app uses Qt under LGPLv3;
  - offer the corresponding source of the Qt version used (including your Qt patches) or a stable link;
  - let users replace the Qt library with their own build. Dynamic DLLs make that simple. Static linking means providing object files or a build that lets users relink.
- **GPL**: also valid. A GPL-3 project can use Qt under GPLv3. Everything linked is then GPL-3, which Rallypoint's engine already is.
- **Commercial**: not needed here.
- Compatibility: LGPLv3 is compatible with GPLv3, so linking Qt into a GPL-3 `WorldBuilderZH.exe` is allowed. The existing FFmpeg (LGPL from vcpkg, README line 331) is a precedent in this repo.
- What the release workflow would need on **Windows** (the editor is a Windows exe; `release.yml` line 804 also checks for `engine/editor/WorldBuilderZH.exe` in the Linux bundle, how it runs there, probably Wine, is UNVERIFIED):
  1. Dynamic Qt: copy `Qt5Core.dll`, `Qt5Gui.dll`, `Qt5Widgets.dll`, plugins (`platforms/qwindows.dll`, `styles`, `imageformats`) via `windeployqt` (the contraZH CMake does this at build). Add `third-party/qt/LICENSE.LGPL-3.0`, `LICENSE.GPL-3.0` and a notice file to the bundle.
  2. Add the Qt source offer. Qt 5.15.2 source tarball is on `download.qt.io` (official_releases/qt/5.15/5.15.2); link to it in the notice and mirror it in the repository's backup script (`scripts/backup-sources.sh` pins downloads) so the link cannot rot.
  3. If you build Qt yourself or use vcpkg, record the exact version and any vcpkg patches (UNVERIFIED which version vcpkg's `qt5-base` resolves to; `QT-BUILD.md` says 5.15.2 for the DLL route only).
  4. Do not use the Qt Company logos or imply a Qt endorsement.
- **Static Qt** (`GeneralsMD/Code/Tools/WorldBuilder/docs/QT-BUILD.md`, section "Static Qt (no Qt DLLs to ship)", `qt5-base[core]:x86-windows-static-md` via vcpkg, +12 MB):
  - It removes the DLL deployment but increases obligations under LGPLv3: users must be able to relink. In a GPL-3 combined work, the whole program's source is already offered under GPLv3, so the recipient can rebuild with a modified Qt anyway. Document the build steps and the exact vcpkg triplet and ports. This is the usual position, **DECISION** for counsel if you want certainty.
  - Keep the Qt LGPLv3 notice and source offer exactly as for dynamic linking.
  - It pulls Qt's own bundled third-party libraries into the exe (for example zlib, libpng, harfbuzz, freetype, pcre2), each with its own notice. `QT-BUILD.md` mentions a zlib name clash. Qt's `LICENSE` files list these (UNVERIFIED which ones are in the `core`-only vcpkg feature). Add them to NOTICE.
  - A static Qt in one exe is harder to swap, so the "user can replace the library" argument rests on the GPL source offer instead of a replaceable DLL. Prefer **dynamic Qt** if you want the least legal exposure.
- Qt binary availability: after 5.15.2, the Qt Company released further 5.15.x binaries to commercial customers only (UNVERIFIED), so stay on 5.15.2 builds (aqtinstall or vcpkg) or build from source.

## 4. Authorship and permission to reuse

- Local git history is useless: the shallow clone has one commit (`git rev-list --count HEAD` = 1, author "triatomic"). The GitHub contributors API (https://api.github.com/repos/triatomic/contraZH/contributors, first page only was readable) lists: triatomic 2307, xezon 895, Andreas-W 378, ThePredatorBG 178, Caball009 170, bobtista 168, Mauller 166, Stubbjax 142, tintinhamans, and more. Most of these are TheSuperHackers upstream authors, not Qt authors. Which of them touched `qt/` is **UNVERIFIED**; use `git log --follow -- GeneralsMD/Code/Tools/WorldBuilder/qt` on a full clone.
- Identifiable authors from content, not headers:
  - `qt/panels/WBQtEntityFinderDialog.ui:14`: "Adriane [ Deathscythe ] & Triatomic | Community Worldbuilder V4.1.2qt_b".
  - `src/WBQtScriptBridge.cpp:1167` and `src/WBQtScriptEditBridge.cpp:149`: "Contact Adriane if you want other parameters to be supported".
  - `GeneralsMD/Code/Tools/WorldBuilder/docs/ChangeLog - Adriane.txt` (393 lines): a feature list (resizable window, one-time EULA, entity icons). It has no copyright or license statement. It mentions a "one-time EULA" in Adriane's build. I found no EULA text in `src/`, `qt/` or `include/` (searched case-insensitively), so it is probably not in this tree. Ask.
  - `tools/worldbuilder_mcp/README.md`: path `F:\githubRepos\WorldbuilderZHAdriane\...`.
  - Upstream chain given in `README.md` lines 3 to 5 of contraZH: fork of Andreas-W/GeneralsGameCode_Modding, which forks TheSuperHackers/GeneralsGameCode.
- Statement permitting reuse: only the repo-level `LICENSE.md` (GPL-3 plus EA terms) and the README sentence "This project is licensed under the GPL-3.0 License" (contraZH `README.md`, around lines 112 to 117). There is no separate grant for the Qt work.
- Conclusion: if the repository has only the GPL, GPL-3 permits copying, modifying and redistributing with the same license, source availability, preserved notices and marking changes (GPLv3 sections 4 to 6, 5(a)). Copyright stays with the individual authors. Reasonable reading: the authors published under the repo license, so the Qt code is GPL-3 (plus EA terms for EA-derived parts). The gap is that the files do not say so and the authors are not named in headers.
- Whether EA's Section 7 terms apply to wholly new, non-EA files such as `qt/*.cpp` is **DECISION**. They apply to the program as a whole. Treat them as applying.
- Attribution to add in Rallypoint:
  - `docs/worldbuilder-qt/NOTICE` or a root `THIRD-PARTY-NOTICES.md` entry: "WorldBuilder Qt front end: from contraZH (https://github.com/triatomic/contraZH, commit `47b7fb8`), by triatomic, Adriane (Deathscythe) and contributors; based on Andreas-W/GeneralsGameCode_Modding and TheSuperHackers/GeneralsGameCode; GPL-3.0 with EA's additional terms."
  - README "Credits and legal" bullet naming contraZH and its authors.
  - Keep each file's existing header. Where there is none, add `// Origin: contraZH <commit>, GPL-3.0 with EA additional terms` rather than inventing a copyright holder. Put that line in the patch only, not in a way that claims authorship.
- "TheSuperHackers @tag" comments (`@feature helmutbuhler 04/09/2025`, `@info`, `@bugfix` etc.): they are attribution and changelog markers by individual authors. Keep them in any code you copy (GPL requires keeping notices, and removing attribution would be poor practice). Do not add new `TheSuperHackers @` tags for Rallypoint's own edits; use a plain comment or a `Rallypoint:` prefix so the tag still means what upstream meant.

## 5. Game assets and IP

- The Qt code bundles no EA game assets: no textures, sounds, models, fonts or `.big` files exist under `qt/` (only `.cpp`, `.h`, `.ui`, `UI_FILES.md`).
- The editor reads the game's `.big` archives and INI files from the user's install at run time. `QT-BUILD.md` states the engine loads shaders "in the game's `shaders\` folder or in a `.big`", and `WorldBuilder.ini` plus `Options.ini` are the player's. Rallypoint's existing patch 0116 already runs the editor in `GEN_ZH_PATH`. This matches README line 343: "Game files: none are included."
- Shaders: `QT-BUILD.md` says shaders are "linked into the exe", including `Trees.vso`. If these are copies of EA shaders from `ShadersZH.big`, they would be EA-originated and covered by the GPL release only if EA published them in the source tree. UNVERIFIED. The `.vso` files' origin was not checked.
- Not checked: whether the `.ui` text or tooltips quote game text. The UI strings are the editor's own.
- `res/` icons and bitmaps: see 2.4. They are WorldBuilder UI art, probably EA's GPL-released resources and edits of them. UNVERIFIED.

## 6. Checklist for Rallypoint

Do not copy code into this repo until the open questions below are answered or you accept the AMBER risk.

**File headers and attribution**
- [ ] Keep every existing header: EA GPL header in `src/WBQtMapGenBridge.cpp`, `WorldBuilderMcpBridge.*`, and the Digia BSD-3 header in each `qt/3rdparty/qtwinmigrate/*` file.
- [ ] Keep the qtwinmigrate `LICENSE` file next to the vendored files.
- [ ] Keep `TheSuperHackers @...` tags in copied code.
- [ ] Do not add false copyright lines for files without headers. Record origin in the patch description and NOTICE.

**Files to add** (as part of the actual reuse change, not this task)
- [ ] `docs/worldbuilder-qt/NOTICE` or a root third-party notices file: contraZH origin and commit, authors, Qt 5.15.2 LGPLv3 notice, qtwinmigrate BSD-3 text, stb (MIT/public domain), EA terms pointer.
- [ ] `third-party/qt/LICENSE.LGPL-3.0` and `LICENSE.GPL-3.0` (take from the Qt 5.15.2 source tarball), plus a Qt source offer link.
- [ ] Update `third-party/README.md` with a Qt row (version, source, license) and any vcpkg ports.
- [ ] Keep the patch under `patches/` (GPL-3, `patches/LICENSE.md` already says so). Do not put it under the MIT root `LICENSE`.

**Release workflow** (`.github/workflows/release.yml`)
- [ ] Copy `engine/LICENSE.md`, the Qt license files and the NOTICE into the Windows engine bundle and the Linux bundle that carries `WorldBuilderZH.exe`, like the existing `cp ra2/native/LICENSE out/ra2native/` lines (489, 577, 659). Confirm today's bundle includes `engine/LICENSE.md` (UNVERIFIED).
- [ ] Install Qt 5.15.2 at a pinned version and hash (aqtinstall pin or vcpkg port version). Add the Qt source tarball URL and SHA-256 to `scripts/backup-sources.sh`.
- [ ] Prefer dynamic Qt. If static, document the exact vcpkg triplet and ports in the repo and in the notice.
- [ ] Extend the bundle check (lines 797 to 806) to assert the license files are present.
- [ ] Add the new job's runtime to `ci.yml` plan hashing as needed (not a license item).

**README text** (Credits and legal section, README lines 320 to 345)
- Add under the engine bullets: "Map editor front end (`engine/.../WorldBuilder/qt`): from [contraZH](https://github.com/triatomic/contraZH) by triatomic and Adriane (Deathscythe) and contributors, GPL-3.0 with EA's additional terms. Uses [Qt 5.15.2](https://www.qt.io) under LGPLv3 (source: <link>) and qtwinmigrate (BSD-3-Clause, Digia)."
- Keep "Not endorsed by or affiliated with Electronic Arts."
- Replace "Community Worldbuilder" branding and the Discord link only after the authors agree, or keep with credit.

**Do not take yet**
- [ ] `res/*.bmp`, `res/*.ico` changed or added, `WB_CommunityLogo.bmp`, the Discord URL, "Adriane ... V4.1.2qt_b" title.

**DECISIONS for a human or lawyer**
1. Accept the repo-level license as the grant for header-less files, or wait for written confirmation.
2. Dynamic vs static Qt (LGPLv3 relinking posture).
3. Whether EA's indemnity and "mark as modified" terms are satisfied by README text alone for the editor.
4. Provenance of the altered EA art and of the linked shaders.

## 7. Suggested issue for contraZH (https://github.com/triatomic/contraZH/issues)

> **Title:** License and attribution for the Qt WorldBuilder (reuse in Rallypoint)
>
> Hi, I maintain Rallypoint (<Rallypoint repo URL>, a launcher and patched GeneralsGameCode for macOS, Linux and Windows). We would like to reuse the Qt WorldBuilder from contraZH (`GeneralsMD/Code/Tools/WorldBuilder/qt`, the `src/WBQt*Bridge.cpp` files, `Core/Tools/WorldBuilderMcp` and `tools/worldbuilder_mcp`), under GPL-3.0 with EA's additional terms, keeping all notices.
>
> Questions:
> 1. The files under `qt/` and most `src/WBQt*` files have no copyright header. Can you confirm they are released under the repository's GPL-3.0 + EA terms, and who the copyright holders are (we see Adriane/Deathscythe and triatomic named in the UI)? Would you accept an added header such as `Copyright (C) <year> <names>; GPL-3.0 with EA additional terms`?
> 2. How would you like to be credited in our README and NOTICE?
> 3. Where do `res/WB_CommunityLogo.bmp`, the changed `Toolbar*.bmp`, `WorldBuilder*.ico` and `IDI_Hide/IDI_Show.ico` come from, and under what terms are they offered?
> 4. Are `qwinhost` and `qwinwidget` unmodified copies of Qt Solutions qtwinmigrate (BSD-3-Clause)? Is any other third-party code pasted into `qt/` or `tools/worldbuilder_mcp`?
> 5. The changelog mentions a one-time EULA. Is any EULA or additional restriction part of the released tree?
> 6. Are the linked shaders (including `Trees.vso`) your own or copied from `ShadersZH.big`?
> 7. May we remove the Discord link and community branding in our copy, or would you prefer we keep it?
>
> Thanks. We will keep all headers and `TheSuperHackers @` tags as they are.

## 8. Sources

- `/tmp/contrazh/LICENSE.md`, `/tmp/contrazh/README.md`
- `/tmp/contrazh/GeneralsMD/Code/Tools/WorldBuilder/qt/3rdparty/qtwinmigrate/LICENSE` and the six files beside it
- `/tmp/contrazh/GeneralsMD/Code/Tools/WorldBuilder/docs/QT-BUILD.md`, `docs/ChangeLog - Adriane.txt`
- `/tmp/contrazh/tools/worldbuilder_mcp/README.md`
- `/home/simeon/repos/rallypoint/README.md` (lines 320 to 345), `agent.md`, `engine/LICENSE.md`, `patches/LICENSE.md`, `third-party/README.md`, `.github/workflows/release.yml`, `launcher/src-tauri/tauri.conf.json`
- https://raw.githubusercontent.com/qtproject/qt-solutions/master/qtwinmigrate/src/qwinhost.cpp
- https://api.github.com/repos/triatomic/contraZH/contributors
- Not fetched (verify): https://www.qt.io/licensing, https://doc.qt.io/qt-5/licenses-used-in-qt.html, https://download.qt.io/official_releases/qt/5.15/5.15.2/
