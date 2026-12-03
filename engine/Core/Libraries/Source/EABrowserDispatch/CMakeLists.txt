add_library(core_browserdispatch INTERFACE)

if(WIN32 OR "${CMAKE_SYSTEM}" MATCHES "Windows")
    if(MINGW AND IDL_COMPILER_FOUND)
        # Use widl for MinGW builds
        add_idl_file(browserdispatch_idl "${CMAKE_CURRENT_LIST_DIR}/BrowserDispatch.idl")
        add_library(core_browserdispatchwin STATIC ${browserdispatch_idl_IID} ${browserdispatch_idl_HEADER})
    elseif(MSVC)
        # Use midl for MSVC builds
        add_custom_command(
            OUTPUT BrowserDispatch_i.c BrowserDispatch.h
            COMMAND midl.exe "${CMAKE_CURRENT_LIST_DIR}\\BrowserDispatch.idl" /header BrowserDispatch.h /iid BrowserDispatch_i.c
            WORKING_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}
            DEPENDS "${CMAKE_CURRENT_LIST_DIR}/BrowserDispatch.idl"
            VERBATIM
        )
        add_library(core_browserdispatchwin STATIC BrowserDispatch_i.c)
    else()
        message(FATAL_ERROR 
            "EABrowserDispatch requires an IDL compiler for Windows builds:\n"
            "  - For MinGW: Install widl (apt-get install wine-stable-dev)\n"
            "  - For MSVC: midl.exe should be in PATH\n"
            "  - For other compilers: Not currently supported")
    endif()
    
    if(TARGET core_browserdispatchwin)
        set_target_properties(core_browserdispatchwin PROPERTIES OUTPUT_NAME browserdispatchwin)
        target_link_libraries(core_browserdispatch INTERFACE core_browserdispatchwin)
    endif()
endif()

target_include_directories(core_browserdispatch INTERFACE ${CMAKE_CURRENT_BINARY_DIR}/..)

# TheSuperHackers @build macOS port: MIDL is unavailable on non-Windows, so the
# generated BrowserDispatch.h is never produced in the binary dir. A hand-written
# stub lives in the source tree (EABrowserDispatch/BrowserDispatch.h); expose its
# parent dir on the include path so "EABrowserDispatch/BrowserDispatch.h" resolves.
if(APPLE)
    target_include_directories(core_browserdispatch INTERFACE ${CMAKE_CURRENT_LIST_DIR}/..)
elseif(UNIX)
    # Core/Libraries/Source also contains debug/debug.h. libstdc++ includes that
    # name, so the parent directory cannot be on the -I path.
    set(_eab_inc ${CMAKE_BINARY_DIR}/linux-includes)
    file(MAKE_DIRECTORY ${_eab_inc})
    if(NOT EXISTS ${_eab_inc}/EABrowserDispatch)
        file(CREATE_LINK ${CMAKE_CURRENT_LIST_DIR} ${_eab_inc}/EABrowserDispatch SYMBOLIC)
    endif()
    target_include_directories(core_browserdispatch INTERFACE ${_eab_inc})
endif()
