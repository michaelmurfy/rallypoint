if(NOT DEFINED RTS_THIRD_PARTY_DIR)
    set(RTS_THIRD_PARTY_DIR "${CMAKE_SOURCE_DIR}/../third-party")
endif()
if((WIN32 AND CMAKE_SIZEOF_VOID_P EQUAL 8) OR (UNIX AND NOT APPLE))
    # binkw32.dll is 32-bit only. The engine plays movies through FFmpeg on 64-bit builds; the Bink stub
    # (every function returns a neutral value) is only linked so that the Bink video player still builds.
    # In-tree copy (third-party/bink).
    set(bink_SOURCE_DIR ${RTS_THIRD_PARTY_DIR}/bink)

    add_library(binkstub STATIC ${bink_SOURCE_DIR}/bink.c)
    target_include_directories(binkstub PUBLIC ${bink_SOURCE_DIR})
    target_compile_definitions(binkstub PUBLIC BINKDLL)
else()
    set(bink_SOURCE_DIR ${RTS_THIRD_PARTY_DIR}/bink)
    add_subdirectory(${bink_SOURCE_DIR} ${CMAKE_BINARY_DIR}/_deps/bink-build)
endif()
