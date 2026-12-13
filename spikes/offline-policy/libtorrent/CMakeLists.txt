cmake_minimum_required(VERSION 3.22)
project(probe_libtorrent LANGUAGES CXX)

add_subdirectory("${LIBTORRENT_SOURCE}" libtorrent EXCLUDE_FROM_ALL)
add_executable(probe-libtorrent main.cpp)
target_link_libraries(probe-libtorrent PRIVATE torrent-rasterbar)
