cmake_minimum_required(VERSION 3.16)
project(fcitx5-mnext CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Fcitx5Core REQUIRED)

set(MNNEXT_ROOT ${CMAKE_CURRENT_SOURCE_DIR}/..)

add_library(fcitx5-mnext MODULE addon.cpp)
set_target_properties(fcitx5-mnext PROPERTIES PREFIX "")
target_include_directories(fcitx5-mnext PRIVATE ${MNNEXT_ROOT}/include)
target_compile_definitions(fcitx5-mnext PRIVATE MNNEXT_DEFAULT_DATA="${MNNEXT_ROOT}/data")
target_link_libraries(fcitx5-mnext PRIVATE
    Fcitx5::Core
    ${MNNEXT_ROOT}/target/release/libmnext.a
    dl pthread m
)

install(TARGETS fcitx5-mnext LIBRARY DESTINATION lib/fcitx5)
install(FILES mnext.conf DESTINATION share/fcitx5/addon)
install(FILES mnext-im.conf DESTINATION share/fcitx5/inputmethod)
