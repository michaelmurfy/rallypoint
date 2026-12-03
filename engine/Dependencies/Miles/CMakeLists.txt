# 64-bit Windows: mss32.dll (Miles) has no 64-bit build and cannot be redistributed, so the part of the Miles
# API that the engine uses is implemented on top of miniaudio (MiniMiles.cpp). The target keeps the name of the
# 32-bit stub library so that the engine links it unchanged.
# miniaudio 0.11.25 (public domain / MIT-0), a single header kept in third-party/miniaudio. Not built on its own.
if(NOT DEFINED RTS_THIRD_PARTY_DIR)
    set(RTS_THIRD_PARTY_DIR "${CMAKE_SOURCE_DIR}/../third-party")
endif()
set(miniaudio_SOURCE_DIR ${RTS_THIRD_PARTY_DIR}/miniaudio)

add_library(milesstub STATIC MiniMiles.cpp MilesLoader.h mss/mss.h)

target_include_directories(milesstub PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}
    ${CMAKE_CURRENT_SOURCE_DIR}/mss
)

target_include_directories(milesstub PRIVATE ${miniaudio_SOURCE_DIR})
if(UNIX AND NOT APPLE)
    target_include_directories(milesstub PRIVATE
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility/osdep_compat
        ${CMAKE_SOURCE_DIR}/Dependencies/Utility)
    target_compile_definitions(milesstub PRIVATE _UNIX)
    target_link_libraries(milesstub PUBLIC pthread)
endif()
target_compile_definitions(milesstub PRIVATE NOMINMAX)
# Movies play their sound through MiniMiles (no OpenAL on this platform).
target_compile_definitions(milesstub PUBLIC RTS_MINIMILES)
