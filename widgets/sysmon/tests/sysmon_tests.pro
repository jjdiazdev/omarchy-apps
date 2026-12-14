QT += core gui testlib

CONFIG += c++17 testcase
TARGET = sysmon_tests
TEMPLATE = app

INCLUDEPATH += ../src

HEADERS += \
    ../src/config.h \
    ../src/metrics.h \
    ../src/theme.h

SOURCES += \
    sysmon_tests.cpp \
    ../src/config.cpp \
    ../src/metrics.cpp \
    ../src/theme.cpp
