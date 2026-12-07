# Veka inside an SFML 3 window (host mode, OpenGL): examples/c/hote_sfml.
#
#   cmake -S examples/c/hote_sfml -B build/hote_sfml
#   cmake --build build/hote_sfml
#   build/hote_sfml/hote_sfml            (Windows: build\hote_sfml\Debug\hote_sfml.exe)
#
# CMake fetches SFML 3 (FetchContent) and runs `cargo build -p veka-ffi`. Not built by the CI.
# Linux: SFML needs the X11/Xrandr/Xcursor/Xi, udev, OpenGL, FreeType development packages.
cmake_minimum_required(VERSION 3.24)
project(veka_hote_sfml CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

include(FetchContent)
FetchContent_Declare(SFML
    GIT_REPOSITORY https://github.com/SFML/SFML.git
    GIT_TAG 3.0.2
    GIT_SHALLOW ON
    EXCLUDE_FROM_ALL
    SYSTEM)
set(SFML_BUILD_AUDIO OFF CACHE BOOL "" FORCE)
set(SFML_BUILD_NETWORK OFF CACHE BOOL "" FORCE)
FetchContent_MakeAvailable(SFML)

set(VEKA_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../../..")
set(VEKA_PROFILE "debug" CACHE STRING "Cargo profile of Veka: debug or release")
if(VEKA_PROFILE STREQUAL "release")
    set(VEKA_CARGO_FLAGS --release)
endif()
set(VEKA_LIB_DIR "${VEKA_ROOT}/target/${VEKA_PROFILE}")
if(WIN32)
    set(VEKA_LIB "${VEKA_LIB_DIR}/veka.dll")
    set(VEKA_IMPLIB "${VEKA_LIB_DIR}/veka.dll.lib")
elseif(APPLE)
    set(VEKA_LIB "${VEKA_LIB_DIR}/libveka.dylib")
else()
    set(VEKA_LIB "${VEKA_LIB_DIR}/libveka.so")
endif()

add_custom_target(veka_cargo
    COMMAND cargo build -p veka-ffi ${VEKA_CARGO_FLAGS}
    WORKING_DIRECTORY "${VEKA_ROOT}"
    BYPRODUCTS "${VEKA_LIB}" ${VEKA_IMPLIB}
    COMMENT "cargo build -p veka-ffi"
    VERBATIM)

add_library(veka SHARED IMPORTED)
set_target_properties(veka PROPERTIES
    IMPORTED_LOCATION "${VEKA_LIB}"
    INTERFACE_INCLUDE_DIRECTORIES "${VEKA_ROOT}/crates/veka-ffi/include;${VEKA_ROOT}/plugins/sfml")
if(WIN32)
    set_target_properties(veka PROPERTIES IMPORTED_IMPLIB "${VEKA_IMPLIB}")
endif()
add_dependencies(veka veka_cargo)

add_executable(hote_sfml main.cpp)
target_link_libraries(hote_sfml PRIVATE veka SFML::Graphics)
if(MSVC)
    target_compile_options(hote_sfml PRIVATE /W4 /utf-8)
else()
    target_compile_options(hote_sfml PRIVATE -Wall -Wextra)
endif()
if(WIN32)
    add_custom_command(TARGET hote_sfml POST_BUILD
        COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${VEKA_LIB}" "$<TARGET_FILE_DIR:hote_sfml>")
else()
    set_target_properties(hote_sfml PROPERTIES BUILD_RPATH "${VEKA_LIB_DIR}")
endif()
