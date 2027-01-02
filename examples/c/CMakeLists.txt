# The examples in C.
#
#   cmake -S examples/c -B build/c
#   cmake --build build/c
#   build/c/counter            (Windows: build\c\Debug\counter.exe)
#
# CMake runs `cargo build -p veka-ffi`, then links the executable to Veka's dynamic library (veka.dll on
# Windows, libveka.dylib on macOS).
cmake_minimum_required(VERSION 3.20)
project(veka_examples C)

set(VEKA_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../..")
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
    INTERFACE_INCLUDE_DIRECTORIES "${VEKA_ROOT}/crates/veka-ffi/include")
if(WIN32)
    set_target_properties(veka PROPERTIES IMPORTED_IMPLIB "${VEKA_IMPLIB}")
endif()
add_dependencies(veka veka_cargo)

# The examples. `shop` shows the .vk language from C, `dock_editor` the veka/dock plugin.
foreach(example counter custom_window colora anima shop blend_modes sign_up_form contacts controls curve_editor inspector dock_editor)
    add_executable(${example} ${example}.c)
    target_link_libraries(${example} PRIVATE veka)
    if(MSVC)
        target_compile_options(${example} PRIVATE /W4 /utf-8)
    else()
        target_compile_options(${example} PRIVATE -Wall -Wextra -pedantic)
    endif()
    if(WIN32)
        # The DLL beside the executable.
        add_custom_command(TARGET ${example} POST_BUILD
            COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${VEKA_LIB}" "$<TARGET_FILE_DIR:${example}>")
    else()
        set_target_properties(${example} PROPERTIES BUILD_RPATH "${VEKA_LIB_DIR}")
    endif()
endforeach()
# `curve_editor` uses `hypotf`.
if(NOT WIN32)
    target_link_libraries(curve_editor PRIVATE m)
endif()
# `shop` reads `shop.vk` in this folder.
target_compile_definitions(shop PRIVATE VEKA_VK_DIR="${CMAKE_CURRENT_SOURCE_DIR}")

# `dock_editor` loads the `veka/dock` plugin: cargo builds it, and its package (`plugin.vk` and `bin/`) is
# made in the build folder.
set(VEKA_DOCK_PACKAGE "${CMAKE_BINARY_DIR}/plugins/veka/dock")
if(WIN32)
    set(VEKA_DOCK_LIB "${VEKA_LIB_DIR}/veka_plugin_dock.dll")
elseif(APPLE)
    set(VEKA_DOCK_LIB "${VEKA_LIB_DIR}/libveka_plugin_dock.dylib")
else()
    set(VEKA_DOCK_LIB "${VEKA_LIB_DIR}/libveka_plugin_dock.so")
endif()
add_custom_target(veka_dock_plugin
    COMMAND cargo build -p veka-plugin-dock ${VEKA_CARGO_FLAGS}
    COMMAND "${CMAKE_COMMAND}" -E make_directory "${VEKA_DOCK_PACKAGE}/bin"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${VEKA_ROOT}/plugins/dock/plugin.vk" "${VEKA_DOCK_PACKAGE}/plugin.vk"
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${VEKA_DOCK_LIB}" "${VEKA_DOCK_PACKAGE}/bin/"
    WORKING_DIRECTORY "${VEKA_ROOT}"
    COMMENT "cargo build -p veka-plugin-dock"
    VERBATIM)
add_dependencies(dock_editor veka_dock_plugin)
target_compile_definitions(dock_editor PRIVATE VEKA_DOCK_PACKAGE="${VEKA_DOCK_PACKAGE}")
