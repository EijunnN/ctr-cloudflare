add_library(ggpo-x STATIC
  src/backends/p2p.cpp
  src/backends/spectator.cpp
  src/backends/synctest.cpp
  src/bitvector.cpp
  src/game_input.cpp
  src/input_queue.cpp
  src/log.cpp
  src/main.cpp
  src/network/udp_proto.cpp
  src/sync.cpp
  src/timesync.cpp
)

if(WIN32)
  target_sources(ggpo-x PRIVATE src/platform_windows.cpp)
else()
  target_sources(ggpo-x PRIVATE src/platform_linux.cpp)
endif()

target_include_directories(ggpo-x PUBLIC include ../enet/include PRIVATE src)
target_link_libraries(ggpo-x PUBLIC enet)
if(NOT MSVC)
  target_compile_options(ggpo-x PRIVATE -w)
endif()
