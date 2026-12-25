# Bundle license files: what each bundle must carry

Plan step S1. Documentation only: no workflow was changed. The workflow edits belong to S2 (Windows reference build) and S16 (packaging). UNVERIFIED marks what could not be confirmed from the files read.

Read: `.github/workflows/release.yml` as in the working tree on the day of writing (it already had uncommitted edits by another step), `scripts/package-linux.sh`, `engine/scripts/package-macos-release.sh`, `launcher/src-tauri/tauri.conf.json`.

## 1. Does `engine/LICENSE.md` reach today's bundles?

Answer: **no step copies it, so it most likely does not. Not run, so UNVERIFIED as a fact about a built installer.**

| Bundle | How the engine folder is made | License file copied? |
|---|---|---|
| Windows x86 engine (`engine-windows`, `release.yml` about lines 205-240) | `Copy-Item` of `*.exe` and `*.dll` from `engine/build/win32/...`, the VC++ and MFC DLLs, `WorldBuilderZH.exe`, symbols kept apart | No `LICENSE` step. The only `.exe` and `.dll` files are copied |
| Windows x64 engine (`engine-windows-x64`, about lines 330-366) | the same pattern from `engine/build/win64-vcpkg/...`, plus `third-party/dxvk/x64/d3d8.dll` and `d3d9.dll` and `assets` | No `LICENSE` step |
| Linux engine (`engine-linux`, `scripts/package-linux.sh engine`) | the stripped `generalszh`, `fonts/` with `fonts/LICENSE` (DejaVu), `assets/` | Only the DejaVu license (`cp .../copyright "$out/engine/fonts/LICENSE"`, line 22). Not `engine/LICENSE.md` |
| macOS engine (`engine-macos`, lines 149-153) | `cp -RL engine/dist/GeneralsZH-macOS-arm64/.` from `engine/scripts/package-macos-release.sh`, plus `assets` | That script (lines 57-67) copies the binary and dylibs only. Whether its payload gets a license file elsewhere is UNVERIFIED (the script was grepped, not read in full) |
| Launcher bundle (`launcher` job, `tauri.conf.json`) | resources `engine`, `ra2engine`, `ra2-mappacks`; Linux copies `WorldBuilderZH.exe` and the MSVC/MFC DLLs into `engine/editor/` (lines 725-735) | `tauri.conf.json` has no license field in `bundle`. The checks at lines 791-806 do not test for any license file |
| RA2 native engine | `cp ra2/native/LICENSE out/ra2native/` (lines 489, 577, 659) | Yes, for `ra2/native/LICENSE` only. This is the pattern to copy |

Consequence: EA's term "any propagation or conveyance ... must include this copyright notice and these terms" is not met by the engine bundles today, with or without the editor. Whether the notices of bundled third-party parts (for example DXVK) reach the bundles was not checked (UNVERIFIED). This is a gap in existing releases, not only in the Qt work. Decision for the user (not made here): fix it for the existing engine in its own change.

**Fixed (change "Bundles: carry engine/LICENSE.md"):** `engine-macos` (Flatten payload), `engine-windows`, `engine-windows-x64` (Collect) and `scripts/package-linux.sh engine` now copy `engine/LICENSE.md` to `LICENSE.md` in the engine folder. The x64 job's copy lands in `engine/x64/` as well, so the 32-bit folder and the x64 folder each have one. The launcher check "The whole engine folder is bundled" fails if `target/release/engine/LICENSE.md` is missing, on all three OSes. The cache keys already hash `engine/` and the workflow file, so a reused engine is rebuilt once. The NOTICE is not copied yet (no Qt editor in the bundle); each copy site has a TODO. Not run in CI: UNVERIFIED on a real build, and the macOS check relies on `target/release/engine` being where tauri-build copies the resources, as the existing assets check already assumes.

## 2. What each bundle must carry once the Qt editor ships

Paths are relative to the bundle's `engine/` folder (the launcher resource), unless noted. Texts come from the sources named; none are typed by hand.

| File | Source | Windows x86 (MFC or Qt 5 editor) | Windows x64 | Linux deb/rpm/tarball (native Qt 6) | macOS (S17) |
|---|---|---|---|---|---|
| `LICENSE.md` (GPL-3.0 with EA's terms) | `engine/LICENSE.md` | yes | yes | yes | yes |
| `licenses/WorldBuilder-NOTICE` | `docs/worldbuilder-qt/NOTICE` | yes, if the editor ships | yes, if the editor ships | yes | yes |
| `licenses/Qt/LICENSE.LGPL3`, `LICENSE.GPL3` | Qt source tarball (TODO, see below) | only if Qt DLLs ship (Qt 5 build) | only if Q3 says x64 Qt 6 | yes, for Qt libraries in the tarball/AppImage. For deb/rpm that depend on distro Qt packages the distro carries them, but the NOTICE and source link still ship (UNVERIFIED as to what a distro requires) | yes |
| Qt source link | in the NOTICE | yes | yes | yes | yes |
| qtwinmigrate BSD-3 text | in the NOTICE (and `qt/3rdparty/qtwinmigrate/LICENSE` in the source tree) | yes while qtwinmigrate is linked | no (not used in Qt 6, S3) | no | no |
| `fonts/LICENSE` (DejaVu) | already copied by `package-linux.sh` | n/a | n/a | already present | n/a |
| stb license block | in the NOTICE once the stb files are imported | yes, if stb is linked | same | same | same |

The editor itself sits in `engine/editor/`. Put `LICENSE.md` and the NOTICE in `engine/` so that one copy covers the engine and the editor.

TODO (S16): the Qt license texts. They come from the Qt source tarball, https://download.qt.io/archive/qt/5.15/5.15.2/submodules/qtbase-everywhere-src-5.15.2.tar.xz (`LICENSE.LGPL3`, `LICENSE.GPL3` in its top folder). Whoever does S16 should copy them to `third-party/qt/` from the tarball of the Qt version that is actually shipped (Qt 6 needs its own tarball and link). `third-party/` is outside the files S1 may edit.

## 3. Workflow changes this implies (not made here)

- Copy `engine/LICENSE.md`, `docs/worldbuilder-qt/NOTICE` and `third-party/qt/LICENSE.*` into `out/engine` of each engine job, next to the existing `cp ra2/native/LICENSE` pattern. The engine jobs are cached by tree hash (`release.yml` lines 59-100): include the new files in the hashed paths, otherwise a reused engine lacks them. `docs/` is not in the hash today: line 93 hashes `engine patches third-party` and the workflow file.
- Extend the "whole engine folder is bundled" check (lines 791-806) to fail when `LICENSE.md` or the NOTICE is missing.
- Add the Qt source tarball URL and SHA-256 to `scripts/backup-sources.sh`.
- For Linux deb and rpm: `tauri.conf.json` has `resources` only. Check where Tauri installs them. Whether the packages also need `/usr/share/doc/rallypoint/copyright` is UNVERIFIED.
