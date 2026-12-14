QT += core gui qml quick

CONFIG += c++17 release
TARGET = sysmon
TEMPLATE = app

# wlr-layer-shell keeps the widget on the desktop or above every window.
LIBS += -lLayerShellQtInterface

HEADERS += \
    src/config.h \
    src/metrics.h \
    src/theme.h \
    src/widgetwindow.h

SOURCES += \
    src/main.cpp \
    src/config.cpp \
    src/metrics.cpp \
    src/theme.cpp \
    src/widgetwindow.cpp

RESOURCES += src/resources.qrc
