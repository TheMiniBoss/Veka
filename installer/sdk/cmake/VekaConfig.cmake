# Veka pour CMake : find_package(Veka REQUIRED) puis target_link_libraries(mon_app PRIVATE Veka::veka).
#
# L'installateur pose ce dossier dans le SDK et la variable VEKA_SDK :
#   cmake -S . -B build -DCMAKE_PREFIX_PATH="$ENV{VEKA_SDK}"
#
#   Veka::veka         bibliothèque dynamique (veka.dll, libveka.dylib)
#   Veka::veka_static  bibliothèque statique (veka.lib, libveka.a)
#   veka_copy_dll(cible)  Windows : copie veka.dll à côté de l'exécutable.

get_filename_component(VEKA_SDK_DIR "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(VEKA_INCLUDE_DIR "${VEKA_SDK_DIR}/include")
# Les bibliothèques système dont a besoin la version statique (`--print native-static-libs`).
set(VEKA_STATIC_LIBS "")
if(EXISTS "${VEKA_SDK_DIR}/lib/veka-static-libs.txt")
    file(READ "${VEKA_SDK_DIR}/lib/veka-static-libs.txt" VEKA_STATIC_LIBS)
    string(STRIP "${VEKA_STATIC_LIBS}" VEKA_STATIC_LIBS)
endif()

if(NOT TARGET Veka::veka)
    add_library(Veka::veka SHARED IMPORTED)
    add_library(Veka::veka_static STATIC IMPORTED)
    set_target_properties(Veka::veka Veka::veka_static PROPERTIES
        INTERFACE_INCLUDE_DIRECTORIES "${VEKA_INCLUDE_DIR}")
    if(WIN32)
        set(VEKA_DLL "${VEKA_SDK_DIR}/lib/veka.dll")
        set_target_properties(Veka::veka PROPERTIES
            IMPORTED_LOCATION "${VEKA_DLL}"
            IMPORTED_IMPLIB "${VEKA_SDK_DIR}/lib/veka.dll.lib")
        set_target_properties(Veka::veka_static PROPERTIES
            IMPORTED_LOCATION "${VEKA_SDK_DIR}/lib/veka.lib")
        separate_arguments(VEKA_STATIC_LIST WINDOWS_COMMAND "${VEKA_STATIC_LIBS}")
        set_target_properties(Veka::veka_static PROPERTIES INTERFACE_LINK_LIBRARIES "${VEKA_STATIC_LIST}")
    elseif(APPLE)
        set_target_properties(Veka::veka PROPERTIES
            IMPORTED_LOCATION "${VEKA_SDK_DIR}/lib/libveka.dylib")
        set_target_properties(Veka::veka_static PROPERTIES
            IMPORTED_LOCATION "${VEKA_SDK_DIR}/lib/libveka.a"
            INTERFACE_LINK_OPTIONS "SHELL:${VEKA_STATIC_LIBS}")
    endif()
endif()

function(veka_copy_dll target)
    if(WIN32)
        add_custom_command(TARGET ${target} POST_BUILD
            COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${VEKA_DLL}" "$<TARGET_FILE_DIR:${target}>")
    elseif(APPLE)
        set_target_properties(${target} PROPERTIES BUILD_RPATH "${VEKA_SDK_DIR}/lib")
    endif()
endfunction()

set(Veka_FOUND TRUE)
