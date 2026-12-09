# Native RA2 / Yuri's Revenge: patches

`sh ra2/native-patches/apply.sh` applies every `NNNN-*.patch` to `ra2/native/` (a pristine copy of
redalert2-modern). Never edit `ra2/native/` and commit it: make a patch.

## Linux x86_64 (patches 0001 build system and tools, 0002 host, port and header compatibility)

Builds `yr-native` (Yuri's Revenge) and `ra2-native` (Red Alert 2) with clang, SDL3 built from source.

**Packages (Debian 13 / Ubuntu 24.04):**

    sudo apt install clang cmake ninja-build python3 zlib1g-dev xvfb \
      libx11-dev libxext-dev libxcursor-dev libxi-dev libxrandr-dev libxkbcommon-dev libwayland-dev \
      libasound2-dev libpulse-dev libudev-dev libdrm-dev libdbus-1-dev

**libc++ is required, not libstdc++.** The recovered sources use a VC6 dialect (`-fshort-wchar`, a 16-bit
`wchar_t`), which libstdc++ does not accept. Use the distribution's libc++ (`libc++-dev libc++abi-dev`) or
point `RA2_LIBCXX_ROOT` at a folder with `include/c++/v1` and `lib/libc++.a`, `lib/libc++abi.a` (a Debian
`.deb` unpacked is enough: no root needed). It is linked statically. Older libc++ than 20 needs one header
changed for `wchar_t` (`tools/libcxx_overlay.py` does it at configure time, nothing is installed).

**Configure and build:**

    mkdir -p build/mingw-headers build/sdl
    tar -xJf ra2/third-party/mingw-w64-headers-llvm-mingw-20261020.tar.xz -C build/mingw-headers
    tar -xzf ra2/third-party/SDL3-3.4.2.tar.gz -C build/sdl
    export RA2_LLVM_MINGW=$PWD/build/mingw-headers
    cmake -S ra2/native -B build/linux -G Ninja -DCMAKE_BUILD_TYPE=Release \
      -DCMAKE_C_COMPILER=clang -DCMAKE_CXX_COMPILER=clang++ -DCMAKE_ASM_COMPILER=clang \
      -DRA2_SDL_SOURCE=$PWD/build/sdl/SDL3-3.4.2 [-DRA2_LIBCXX_ROOT=<libc++ folder>] \
      -DRA2_NATIVE_YR=ON -DRB_DATA_DIR=<RA2 install folder>
    ninja -C build/linux -j6 yr-native ra2-native

`RA2_LLVM_MINGW` is only for the Windows headers the sources are compiled against (vendored in `ra2/third-party`,
rewritten for x86_64 Linux at configure time). `nm` and `c++filt` must be LLVM's (package `llvm`; patch 0021 finds
`llvm-nm` or `llvm-nm-NN` and refuses GNU's, which silently gives wrong data). The configure step and the data/layout steps take about 15 minutes on the first run.

**Run:** `xvfb-run -a build/linux/yr-native --data-dir <game folder>` (`SDL_VIDEODRIVER=x11` or `wayland` on a desktop).

**Folders:** settings and saves in `$XDG_DATA_HOME/RA2Native` (default `~/.local/share/RA2Native`), logs in
`$XDG_STATE_HOME/RA2Native/Logs` (default `~/.local/state/RA2Native/Logs`). The game files are read from
`--data-dir` / `RA2_DATA_DIR` and never written.

**Tests:** `xvfb-run -a -s "-screen 0 3840x2160x24" ctest --test-dir build/linux -L ra2-quick` and `-R '^yr-native'`.
A test that skips (77) is not a pass. Three things the scripted tests assume:

- **Play size.** Their clicks are placed for 1024x768 (RA2) and 800x600 (Yuri's Revenge). A Steam install says 640x480 in
  `RA2.INI` / `RA2MD.INI`, so give `RB_DATA_DIR` and `RA2_NATIVE_YR_DATA_DIR` a folder of symlinks to the install with those two
  files copied and `ScreenWidth` / `ScreenHeight` changed (the install itself is read only).
- **Screen size.** The layout tests open windows up to 1920x1080: use a 3840x2160 Xvfb screen as above.
- **Saved games.** `ra2-native-resave` and `ra2-native-original` need the maintainer's own `ALL01T.sav` in the data folder and
  skip without it.

The intro movies and the 4 s timing calibration at start-up make every test about 20 s slower to reach the menu than on a
GPU machine under software Vulkan; `SDL_VIDEODRIVER=dummy` (no `xvfb-run`) is faster and works for the input-script tests.

**Linux-only choices, for the next person:**

- `GetWindow` is renamed `Ra2GetWindow` in the game units and the port (`-DGetWindow=Ra2GetWindow`). SDL3's static library
  exports a global `GetWindow`, and `--allow-multiple-definition` (which replaces the Mac's `weaken_duplicates.py`) keeps
  the first definition: the game called into SDL and crashed in the first dialog. Any future Win32 stub with the name of a
  non-static SDL function will do the same: `nm -g libSDL3.a` against the port's names finds them.
- `link_closure.py` has to know libc++'s archives (`RA2_LIBCXX_ARCHIVES`), or it makes a zero-filled hole for every libc++
  symbol (and calls it as code). GNU `c++filt` does not strip the extra underscore of the Mach-O spelling (`__Z...`), which a
  Mac's does: `host_tools.demangle_lines` does it, for every tool that demangles.
- `atexit` is in `libc_nonshared.a`, not libc.so: the closure is told it is defined.

**Not ported:** `yr-native-member-aliases` (it reads Mach-O `nm` output; it fails on Linux and is left alone).

## Launch-file options with no original lobby equivalent (patch 0101)

`AutoRepair`, `CrateMinimum`, `AIBoost` and `AITakeover` of the launch file (`ra2/README.md`). Yuri's Revenge only: the native RA2
build has no launch file yet. Off or absent is the original game. Every machine reads the same file and applies the same values at the
same point of the scenario start, with no clock and no local random number. Each one logs a `launch:` line to stderr (so to `engine.log`).

- **`AutoRepair=yes`**: `[IQ] RepairSell=0` after all rules are read (CnCNet's spawner does the same). The game repairs a building when
  `House->IQ >= RepairSell`, so computer and human buildings repair on their own.
- **`CrateMinimum=N`**: `[CrateRules] CrateMinimum` is raised to N (CrateMaximum with it); the game places `max(CrateMinimum, players)`
  crates at the start, `launch: N crates placed at the start`. Needs `Crates=yes`.
- **`AIBoost=1..3`**, computer houses only, using the rules' own knobs: the difficulty it plays at (level 1: at least Normal, 2 and 3: at
  least Brutal), `TeamDelays`, build and repair delay x 0.74 / 0.59 / 0.50, build time x 0.9 / 0.8 / 0.7, price x 1.0 / 0.9 / 0.8, starting
  credits +0 / +20 / +40 per cent. No free income (that would be new behaviour).
- **`AITakeover=yes`** (network): a player who leaves (the EXIT event) or whose connection is lost (REMOVEPLAYER) is handed to the
  computer instead of being defeated. The original already does this when a recording plays (`queue.cpp`: not human, maximum IQ,
  named Computer, computer players paranoid); the option switches the same code on for a live game. Events run on every machine at
  the same frame.

## Picture options (patch 0120, `RA2_GFX`)

The launcher's `RA2_GFX="Scale=..;Smooth=0..2;Bloom=0..2;Vignette=0..2;Grade=standard|warm|cool|vivid"` is read by the SDL host
(`platform/sdl/gfx_post.hpp`), presentation only; absent is the picture as before. `Scale` picks the port's own scaling mode
(`auto` keeps the Picture scaling enhancement; `integer` is nearest with a whole device-pixel scale, in the main layout only).
Grade, bloom and vignette cover the map view in play (not menus, movies or the sidebar); Smooth covers the whole picture.
`Sprites`, `ZoomSmooth` and `ZoomRange` of the old engine are ignored: the port has HD vehicles and its own 0.5x to 3x map zoom.
`RA2_NATIVE_GFX_COMPARE=1` with `RA2_NATIVE_WINDOW_DUMP` also writes `<file>.<n>.plain.bmp`, the same picture without the effects.
