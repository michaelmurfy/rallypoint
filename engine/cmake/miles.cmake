if(APPLE)
    # On macOS we ship a real Miles impl (AVAudioEngine + AudioToolbox) instead
    # of fetching the no-op stub. The local project still produces the
    # `milesstub` / `mss32` target so downstream linkage is unchanged.
    add_subdirectory(${CMAKE_CURRENT_LIST_DIR}/miles_apple
                     ${CMAKE_BINARY_DIR}/miles_apple-build)
elseif((WIN32 AND CMAKE_SIZEOF_VOID_P EQUAL 8) OR (UNIX AND NOT APPLE))
    # mss32.dll is a 32-bit library: implement the Miles API the engine uses on top of miniaudio.
    add_subdirectory(${CMAKE_CURRENT_LIST_DIR}/../Dependencies/Miles ${CMAKE_BINARY_DIR}/miles_x64-build)
else()
    # In-tree copy (third-party/miles).
    if(NOT DEFINED RTS_THIRD_PARTY_DIR)
        set(RTS_THIRD_PARTY_DIR "${CMAKE_SOURCE_DIR}/../third-party")
    endif()
    set(miles_SOURCE_DIR ${RTS_THIRD_PARTY_DIR}/miles)
    add_subdirectory(${miles_SOURCE_DIR} ${CMAKE_BINARY_DIR}/_deps/miles-build)
endif()
