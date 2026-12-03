# Linux x86_64. The game window is X11 (XWayland on a Wayland desktop) and the picture is the native Vulkan renderer.
if(UNIX AND NOT APPLE)
    message(STATUS "Configuring Linux build settings")
    if(NOT CMAKE_SIZEOF_VOID_P EQUAL 8)
        message(FATAL_ERROR "The Linux build requires 64-bit pointers.")
    endif()
    add_compile_options(
        -fno-strict-aliasing
        -ffp-contract=off
        -fdeclspec
        -Wno-deprecated-declarations
        -Wno-ignored-attributes
    )
    add_compile_definitions(_USE_MATH_DEFINES RTS_PLATFORM_LINUX=1 _snprintf=snprintf _vsnprintf=vsnprintf)
    # One binary for Debian, Ubuntu, Fedora and Arch: the C++ runtime travels with the executable.
    # Vulkan, X11 and ALSA stay shared libraries. Their sonames are the same on those distros.
    add_link_options(-static-libstdc++ -static-libgcc)
    find_package(X11 REQUIRED)
    add_library(linux_sys INTERFACE)
    target_link_libraries(linux_sys INTERFACE X11::X11 ${CMAKE_DL_LIBS} pthread)
endif()
