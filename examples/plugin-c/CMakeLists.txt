# An example Veka plugin in C. It builds a ready package in the build folder:
#
#   cmake -S examples/plugin-c -B build/plugin-c
#   cmake --build build/plugin-c --config Release
#   → build/plugin-c/hello-c/ (plugin.vk + bin/), to copy into a project's Plugins/veka/hello-c/
#
# Only the headers are needed (veka_plugin.h, and veka_api.h with veka.h for views): a plugin does not
# link to Veka, Veka hands it tables of functions.
cmake_minimum_required(VERSION 3.16)
project(veka_plugin_hello_c C)

set(VEKA_PLUGIN_INCLUDE "${CMAKE_CURRENT_SOURCE_DIR}/../../crates/veka-plugin/include"
    CACHE PATH "The folder of veka_plugin.h")
set(VEKA_INCLUDE "${CMAKE_CURRENT_SOURCE_DIR}/../../crates/veka-ffi/include"
    CACHE PATH "The folder of veka.h and veka_api.h")
set(PACKAGE "${CMAKE_BINARY_DIR}/hello-c")

add_library(veka_hello_c SHARED hello_c.c)
target_include_directories(veka_hello_c PRIVATE "${VEKA_PLUGIN_INCLUDE}" "${VEKA_INCLUDE}")
set_target_properties(veka_hello_c PROPERTIES
    C_VISIBILITY_PRESET hidden
    # `$<1:>`: no Debug/Release subfolder with multi-configuration generators (Visual Studio, Xcode).
    RUNTIME_OUTPUT_DIRECTORY "${PACKAGE}/bin$<1:>"
    LIBRARY_OUTPUT_DIRECTORY "${PACKAGE}/bin$<1:>")
configure_file(plugin.vk "${PACKAGE}/plugin.vk" COPYONLY)
