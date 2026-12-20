# GoXLR Split Chat Mic: a two-channel mic with the GoXLR's Chat Mic on channels 1-2,
# for apps that only read the first two channels of a device (Discord).
# A macOS Audio Server plug-in, built on libASPL (MIT).
cmake_minimum_required(VERSION 3.20)

# Both Mac chips. Must be set before project().
set(CMAKE_OSX_ARCHITECTURES "arm64;x86_64" CACHE STRING "")
set(CMAKE_OSX_DEPLOYMENT_TARGET "11.0" CACHE STRING "")

project(GoXLRSplitMic CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

set(DRIVER_NAME "GoXLR Split Mic")
set(DRIVER_BINARY "GoXLRSplitMic")
set(DRIVER_VERSION "0.2.0")
set(DRIVER_IDENTIFIER "com.goxlr-split.mic-driver")
# The plug-in's factory ID. Fixed for good: macOS matches the plug-in by it.
set(DRIVER_FACTORY_UID "79F6D63A-B11F-4D4F-8D28-9A9FF41E46D7")
set(DRIVER_ENTRYPOINT "GoXLRSplitMicEntryPoint")

# Empty builds ad-hoc signed only. scripts/build-driver.sh passes the Apple Development identity.
set(CODESIGN_ID "" CACHE STRING "Code signing identity")

include(ExternalProject)
# The architecture list holds a ";", which ExternalProject would split.
string(REPLACE ";" "|" LIBASPL_ARCHS "${CMAKE_OSX_ARCHITECTURES}")
ExternalProject_Add(libASPL
  GIT_REPOSITORY https://github.com/gavv/libASPL.git
  # v3.1.2
  GIT_TAG 47f688ed6bb637ab8b7f4b36864734b2b1f69b6b
  GIT_SHALLOW OFF
  LIST_SEPARATOR |
  CMAKE_ARGS
    -DCMAKE_INSTALL_PREFIX=<INSTALL_DIR>
    -DCMAKE_BUILD_TYPE=Release
    -DBUILD_TESTING=OFF
    -DCMAKE_OSX_ARCHITECTURES=${LIBASPL_ARCHS}
    -DCMAKE_OSX_DEPLOYMENT_TARGET=${CMAKE_OSX_DEPLOYMENT_TARGET}
  BUILD_BYPRODUCTS <INSTALL_DIR>/lib/libASPL.a
  LOG_CONFIGURE ON
  LOG_BUILD ON
  LOG_INSTALL ON
)
ExternalProject_Get_Property(libASPL INSTALL_DIR)
set(LIBASPL_PREFIX "${INSTALL_DIR}")

# MODULE gives a loadable bundle binary, which is what an Audio Server plug-in is.
add_library(GoXLRSplitMic MODULE src/Driver.cpp)
add_dependencies(GoXLRSplitMic libASPL)
# SYSTEM: libASPL's own headers do not pass our strict warnings.
target_include_directories(GoXLRSplitMic SYSTEM PRIVATE "${LIBASPL_PREFIX}/include")
target_link_libraries(GoXLRSplitMic PRIVATE
  "${LIBASPL_PREFIX}/lib/libASPL.a"
  "-framework CoreFoundation"
  "-framework CoreAudio"
)
target_compile_options(GoXLRSplitMic PRIVATE -Wall -Wextra -Werror)

set_target_properties(GoXLRSplitMic PROPERTIES
  OUTPUT_NAME "${DRIVER_BINARY}"
  BUNDLE TRUE
  BUNDLE_EXTENSION "driver"
  PREFIX ""
  SUFFIX ""
  MACOSX_BUNDLE_INFO_PLIST "${CMAKE_CURRENT_SOURCE_DIR}/Info.plist.in"
  MACOSX_BUNDLE_BUNDLE_NAME "${DRIVER_NAME}"
  MACOSX_BUNDLE_BUNDLE_VERSION "${DRIVER_VERSION}"
  MACOSX_BUNDLE_SHORT_VERSION_STRING "${DRIVER_VERSION}"
  MACOSX_BUNDLE_GUI_IDENTIFIER "${DRIVER_IDENTIFIER}"
)

if(NOT CODESIGN_ID STREQUAL "")
  add_custom_command(TARGET GoXLRSplitMic POST_BUILD
    COMMAND codesign --force --timestamp=none -s "${CODESIGN_ID}" "$<TARGET_BUNDLE_DIR:GoXLRSplitMic>"
    COMMENT "Signing the driver"
    VERBATIM
  )
endif()
