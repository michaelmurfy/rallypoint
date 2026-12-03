if(NOT DEFINED RTS_THIRD_PARTY_DIR)
    set(RTS_THIRD_PARTY_DIR "${CMAKE_SOURCE_DIR}/../third-party")
endif()
if(WIN32 AND CMAKE_SIZEOF_VOID_P EQUAL 8)
    # 64-bit Windows. Only the headers of min-dx8-sdk are used here; its static libs are x86-only and
    # include d3dx8.lib.
    #  - d3d8.lib is generated as an import library for Direct3DCreate8. At run time d3d8.dll is DXVK's
    #    (Direct3D 8 -> Vulkan) next to the exe: 64-bit Windows has no system d3d8.dll.
    #  - dinput8.lib / dxguid.lib come from the Windows SDK.
    #  - Dependencies/D3DX8Compat provides the subset of d3dx8 the game needs.
    set(RTS_USE_D3DX8_COMPAT TRUE)

    # In-tree copy (third-party/dx8): headers only here.
    set(dx8_SOURCE_DIR ${RTS_THIRD_PARTY_DIR}/dx8)

    set(_d3d8_libdir "${CMAKE_BINARY_DIR}/d3d8_x64")
    file(MAKE_DIRECTORY "${_d3d8_libdir}")
    file(WRITE "${_d3d8_libdir}/d3d8.def" "LIBRARY d3d8
EXPORTS
    Direct3DCreate8
")
    if(NOT EXISTS "${_d3d8_libdir}/d3d8.lib")
        execute_process(
            COMMAND "${CMAKE_AR}" /nologo /machine:x64 "/def:${_d3d8_libdir}/d3d8.def" "/out:${_d3d8_libdir}/d3d8.lib"
            RESULT_VARIABLE _lib_result
        )
        if(NOT _lib_result EQUAL 0)
            message(FATAL_ERROR "Could not generate the x64 d3d8 import library")
        endif()
    endif()

    add_subdirectory(Dependencies/D3DX8Compat)

    add_library(d3d8lib INTERFACE)
    target_include_directories(d3d8lib INTERFACE ${dx8_SOURCE_DIR})
    target_compile_definitions(d3d8lib INTERFACE BUILD_WITH_D3D8)
    target_link_directories(d3d8lib BEFORE INTERFACE ${_d3d8_libdir})
    target_link_libraries(d3d8lib INTERFACE d3d8 dinput8 dxguid deps_d3dx8compat legacy_stdio_definitions)

    # The native Vulkan renderer (gfx_vulkan.cpp, the launcher's Enhanced renderer). Header only and kept in the tree: the
    # loader (vulkan-1.dll, part of the graphics driver) is opened at run time, and only when GENERALS_GFX=vulkan is set.
    target_include_directories(d3d8lib INTERFACE ${CMAKE_SOURCE_DIR}/Dependencies/Vulkan-Headers/include)
    target_compile_definitions(d3d8lib INTERFACE VK_NO_PROTOTYPES VK_USE_PLATFORM_WIN32_KHR)
else()
    set(RTS_USE_D3DX8_COMPAT FALSE)

    # In-tree copy (third-party/dx8).
    set(dx8_SOURCE_DIR ${RTS_THIRD_PARTY_DIR}/dx8)
    add_subdirectory(${dx8_SOURCE_DIR} ${CMAKE_BINARY_DIR}/_deps/dx8-build)
endif()

if(APPLE)
    # The min-dx8-sdk defines an INTERFACE target `d3d8lib` that links the bare
    # names `d3d8 dinput8 dxguid` (and `d3dx8`/`d3dx8d` on MSVC/MinGW). On Windows
    # those resolve to import libraries; on macOS they would become dangling
    # `-ld3d8` etc. flags. CMake resolves a bare name in target_link_libraries to
    # an existing TARGET of that name in preference to `-l`, so we create static
    # library targets with exactly those names backed by a fail-cleanly stub.
    #
    # min-dx8-sdk only defines `d3d8lib`; the names below are free.
    # Milestone 1: real Metal-backed DX8 device.
    #   dx8_stub.cpp     - DirectInput / D3DX math + fail-clean helpers (unchanged).
    #   dx8_device.cpp   - IDirect3D8 / IDirect3DDevice8 / resource COM subclasses
    #                      + Direct3DCreate8 (plain C++).
    #   metal_backend.mm - Cocoa window + Metal device/queue/layer (Objective-C++).
    add_library(d3d8 STATIC
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/dx8_stub.cpp
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/dx8_device.cpp
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/metal_backend.mm
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/gdi_text.mm
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/apple_ani_cursor.mm
    )
    # core_config (osdep_compat include path + _UNIX) is not defined yet at this
    # include point, so add the Win32 shim path and UNIX define directly.
    # (RegistryClass stub lives in core_wwlib where the WWLib headers/PCH exist.)
    target_include_directories(d3d8 PRIVATE
        ${dx8_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility/osdep_compat
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility
    )
    target_compile_definitions(d3d8 PRIVATE _UNIX)
    # The .mm file needs the Metal/AppKit frameworks; the C++ device code does not,
    # but linking them on the static lib's consumers is simplest via the interface.
    target_link_libraries(d3d8 PUBLIC apple_frameworks)

    add_library(dinput8 INTERFACE)
    target_link_libraries(dinput8 INTERFACE d3d8)

    add_library(dxguid INTERFACE)
    target_link_libraries(dxguid INTERFACE d3d8)

    add_library(d3dx8 INTERFACE)
    target_link_libraries(d3dx8 INTERFACE d3d8)

    add_library(d3dx8d INTERFACE)
    target_link_libraries(d3dx8d INTERFACE d3d8)

    # Milestone 1 verification: a tiny standalone executable that exercises the
    # Metal backend (Direct3DCreate8 -> CreateDevice -> Clear+Present loop)
    # without booting the full game. Run it; a window should appear and clear.
    add_executable(metal_smoketest ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/metal_smoketest.cpp)
    target_include_directories(metal_smoketest PRIVATE
        ${dx8_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility/osdep_compat
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility
    )
    target_compile_definitions(metal_smoketest PRIVATE _UNIX)
    target_link_libraries(metal_smoketest PRIVATE d3d8 apple_frameworks)
endif()

if(UNIX AND NOT APPLE)
    set(RTS_USE_D3DX8_COMPAT TRUE)
    add_subdirectory(${CMAKE_SOURCE_DIR}/Dependencies/D3DX8Compat ${CMAKE_BINARY_DIR}/d3dx8compat)
    target_include_directories(deps_d3dx8compat PRIVATE
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility/osdep_compat
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility)
    target_compile_definitions(deps_d3dx8compat PRIVATE _UNIX)
    add_library(d3d8 STATIC
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/dx8_stub.cpp
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/linux_window.cpp
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/linux_cursor.cpp
        ${CMAKE_CURRENT_LIST_DIR}/dx8_stub/gdi_text_linux.cpp
    )
    find_package(Freetype REQUIRED)
    target_include_directories(d3d8 PRIVATE
        ${dx8_SOURCE_DIR}
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility/osdep_compat
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility
    )
    target_compile_definitions(d3d8 PRIVATE _UNIX)
    target_link_libraries(d3d8 PUBLIC linux_sys deps_d3dx8compat Freetype::Freetype)
    add_library(dinput8 INTERFACE)
    target_link_libraries(dinput8 INTERFACE d3d8)
    add_library(dxguid INTERFACE)
    target_link_libraries(dxguid INTERFACE d3d8)
    add_library(d3dx8 INTERFACE)
    target_link_libraries(d3dx8 INTERFACE d3d8)
    add_library(d3dx8d INTERFACE)
    target_link_libraries(d3dx8d INTERFACE d3d8)
endif()
