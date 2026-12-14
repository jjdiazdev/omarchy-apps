#pragma once

#include <QObject>
#include <QPointer>
#include <QQuickView>

#include "config.h"

namespace LayerShellQt { class Window; }
class Metrics;
class Theme;

// The widget surface: a borderless QQuickView placed with wlr-layer-shell, so
// Hyprland keeps it on the desktop (bottom layer, under every window) or above
// everything (overlay layer), on every workspace, without taking focus.
class WidgetWindow : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString style READ style NOTIFY changed)
    Q_PROPERTY(double scale READ scale NOTIFY changed)
    Q_PROPERTY(bool glass READ glass NOTIFY changed)
    Q_PROPERTY(bool locked READ locked NOTIFY changed)
    Q_PROPERTY(bool overlay READ overlay NOTIFY changed)
    Q_PROPERTY(bool dragMode READ dragMode NOTIFY changed)

public:
    WidgetWindow(ConfigWatcher *config, Metrics *metrics, Theme *theme, QObject *parent = nullptr);
    ~WidgetWindow() override;

    QString style() const { return m_settings.style; }
    double scale() const { return m_settings.size / 100.0; }
    bool glass() const { return m_settings.glass; }
    // Drag mode lifts the widget above every window and makes it take the
    // pointer, whatever the layer and lock settings say, until it is done.
    bool locked() const { return m_settings.lock && !m_settings.drag; }
    bool overlay() const { return m_settings.layer == QLatin1String("overlay"); }
    bool dragMode() const { return m_settings.drag; }
    bool onTop() const { return overlay() || m_settings.drag; }

    // Called by the drag handle with the pointer movement since the press,
    // in surface pixels. The surface follows, so the press point stays put.
    Q_INVOKABLE void dragBy(double dx, double dy);
    Q_INVOKABLE void dragEnd();
    Q_INVOKABLE void toggleLayer();
    // Leaves drag mode: keeps the new place and fixes the widget there.
    Q_INVOKABLE void finishDrag();

    QString error() const { return m_error; }

signals:
    void changed();

private:
    void createView();
    void apply(const Settings &previous);
    void applyGeometry();
    QScreen *targetScreen() const;

    ConfigWatcher *m_config;
    Metrics *m_metrics;
    Theme *m_theme;
    QPointer<QQuickView> m_view;
    LayerShellQt::Window *m_layer = nullptr;
    Settings m_settings;
    bool m_dragging = false;
    QString m_error;
};
