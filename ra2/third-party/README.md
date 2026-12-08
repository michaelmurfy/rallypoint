# ra2/third-party

Source the native Red Alert 2 / Yuri's Revenge build reads, kept here so building needs no other repository.
The port itself (redalert2-modern, with the decompiled game code it builds from) is `ra2/native/`.

| File | Source | Licence |
|---|---|---|
| `SDL3-3.4.2.tar.gz` | libsdl-org/SDL release 3.4.2, unchanged (SHA-256 `ef39a2e3f9a8a78296c40da701967dd1b0d0d6e267e483863ce70f8a03b4050c`) | zlib |
| `mingw-w64-headers-llvm-mingw-20261020.tar.xz` | `generic-w64-mingw32/include` of mstorsjo/llvm-mingw release 20261020 (the mingw-w64 Win32 and DirectX headers), without `include/c++` (libc++, which the builds take from the host). Made with `tar --sort=name --mtime='2026-10-20 00:00Z' --owner=0 --group=0 --numeric-owner --exclude=generic-w64-mingw32/include/c++ -cf - generic-w64-mingw32/include \| xz -9e` | mingw-w64 headers: public domain, with some files under ZPL-2.1 or LGPL-2.1+ (Wine-derived); each file says which |

The game's sources include the Windows headers even on Linux and macOS: the build rewrites them for the host
(`yr/tools/yr_sdk.py`). Linux and macOS builds extract the headers tarball and point `RA2_LLVM_MINGW` at that folder;
nothing else of llvm-mingw is needed there.

Not vendored, because they are tools rather than source: the compilers (clang, and for the Windows build the
llvm-mingw cross toolchain, which the release job downloads pinned by SHA-256), CMake, Ninja, Python and the host's
libc++.
