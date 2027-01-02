# find_package(VekaOpenGL REQUIRED), then target_link_libraries(my_game PRIVATE Veka::opengl).
#
#   cmake -S . -B build -DCMAKE_PREFIX_PATH=<the folder of the plugin>
#
#   Veka::opengl             Veka with OpenGL (veka.dll), in place of Veka::veka, and the folder of veka_sfml.hpp
#   veka_copy_opengl(target)  copies veka.dll next to the program
get_filename_component(VEKA_OPENGL_DIR "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
if(NOT TARGET Veka::opengl)
    add_library(Veka::opengl SHARED IMPORTED)
    set_target_properties(Veka::opengl PROPERTIES
        IMPORTED_LOCATION "${VEKA_OPENGL_DIR}/lib/veka.dll"
        IMPORTED_IMPLIB "${VEKA_OPENGL_DIR}/lib/veka.dll.lib"
        INTERFACE_INCLUDE_DIRECTORIES "${VEKA_OPENGL_DIR}/include")
endif()

function(veka_copy_opengl target)
    add_custom_command(TARGET ${target} POST_BUILD
        COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${VEKA_OPENGL_DIR}/lib/veka.dll" "$<TARGET_FILE_DIR:${target}>")
endfunction()
