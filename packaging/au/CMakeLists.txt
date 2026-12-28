# Builds "Session Drummer.component" (Audio Unit v2, for Logic Pro / GarageBand /
# MainStage) by wrapping the CLAP that `cargo xtask bundle-universal` produces.
# macOS only. The CLAP is embedded inside the .component, so it's self-contained.
#
#   cmake -S packaging/au -B target/au \
#         -DSD_CLAP="$PWD/target/bundled/Session Drummer.clap" -DCMAKE_BUILD_TYPE=Release
#   cmake --build target/au
#
# All three plug-ins in the CLAP become Audio Units: "Session Drummer" (aumu, an
# instrument with stereo + multi-output), "Session Drummer FX" (aufx) and
# "Session Drummer MIDI" (aumi, for Logic's MIDI FX slot).
cmake_minimum_required(VERSION 3.21)

set(CMAKE_OSX_ARCHITECTURES "arm64;x86_64" CACHE STRING "")
set(CMAKE_OSX_DEPLOYMENT_TARGET "11.0" CACHE STRING "")
set(CMAKE_CXX_STANDARD 17)

project(session-drummer-au VERSION 0.11.0 LANGUAGES C CXX OBJC OBJCXX)

if (NOT DEFINED SD_CLAP)
    message(FATAL_ERROR "Pass -DSD_CLAP=/path/to/Session Drummer.clap")
endif()

include(FetchContent)
set(CLAP_WRAPPER_DOWNLOAD_DEPENDENCIES TRUE CACHE BOOL "" FORCE)
FetchContent_Declare(clap-wrapper
    GIT_REPOSITORY https://github.com/free-audio/clap-wrapper.git
    # pinned: a newer wrapper could change how AU state/ids are generated
    GIT_TAG c3a2531a5e66572b4246fc64271e2103d0de37bb)
FetchContent_MakeAvailable(clap-wrapper)

add_library(session_drummer_auv2 MODULE)
target_add_auv2_wrapper(
    TARGET session_drummer_auv2
    OUTPUT_NAME "Session Drummer"
    BUNDLE_IDENTIFIER "com.hirephaze.session-drummer"
    BUNDLE_VERSION "${PROJECT_VERSION}"
    # NEVER change these two: Logic finds a saved plug-in by manufacturer code +
    # subtype. Subtypes are derived from the CLAP ids (com.hirephaze.session-drummer
    # and ...-fx); type comes from the first CLAP feature (instrument / audio-effect).
    MANUFACTURER_NAME "Session Drummer"
    MANUFACTURER_CODE "SDrm"
    MACOS_EMBEDDED_CLAP_LOCATION "${SD_CLAP}"
)
