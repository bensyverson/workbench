# The spike's ESP-IDF app: every emitted unit of main/units/, run once each in a task of its own.
cmake_minimum_required(VERSION 3.22)
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
idf_build_set_property(MINIMAL_BUILD ON)
project(bench_spike)
