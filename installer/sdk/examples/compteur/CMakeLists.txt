# Un compteur en C avec le SDK Veka installé.
#
#   cmake -S . -B build -DCMAKE_PREFIX_PATH="%VEKA_SDK%"      (macOS : le SDK installé par Veka est dans
#   cmake --build build                                        ~/Library/Application Support/Veka/SDK/current)
cmake_minimum_required(VERSION 3.20)
project(compteur C)

if(DEFINED ENV{VEKA_SDK})
    list(APPEND CMAKE_PREFIX_PATH "$ENV{VEKA_SDK}")
endif()
find_package(Veka REQUIRED CONFIG PATHS "${CMAKE_CURRENT_SOURCE_DIR}/../..")

add_executable(compteur compteur.c)
target_link_libraries(compteur PRIVATE Veka::veka)
veka_copy_dll(compteur)
