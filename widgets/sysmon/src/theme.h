#pragma once

#include <QColor>
#include <QFileSystemWatcher>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>

// Follows the active Omarchy theme. Every key of colors.toml is exposed to
// QML through `colors`, plus a few named roles the widget styles use.
// Watching follows the Omarchy app template (Omacut, MIT): a theme switch
// replaces the theme directory, so the watcher is re-armed on every change.
class Theme : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantMap colors READ colors NOTIFY changed)
    Q_PROPERTY(bool light READ light NOTIFY changed)
    Q_PROPERTY(QString name READ name NOTIFY changed)
    Q_PROPERTY(QColor accent READ accent NOTIFY changed)
    Q_PROPERTY(QColor foreground READ foreground NOTIFY changed)
    Q_PROPERTY(QColor dim READ dim NOTIFY changed)
    Q_PROPERTY(QColor muted READ muted NOTIFY changed)
    Q_PROPERTY(QColor warning READ warning NOTIFY changed)
    Q_PROPERTY(QColor critical READ critical NOTIFY changed)
    Q_PROPERTY(QColor background READ background NOTIFY changed)
    Q_PROPERTY(QColor halo READ halo NOTIFY changed)
    Q_PROPERTY(int radius READ radius NOTIFY changed)

public:
    // `directory` is the Omarchy "current" state directory; tests pass a fixture.
    explicit Theme(const QString &directory = {}, QObject *parent = nullptr);

    static QVariantMap parseColors(const QByteArray &toml);

    QVariantMap colors() const { return m_colors; }
    bool light() const;
    QString name() const { return m_name; }
    QColor accent() const { return color("accent", "#FFD60A"); }
    QColor foreground() const { return color("foreground", "#e6e6e6"); }
    QColor dim() const { return color("light_foreground", "#b0b0b0"); }
    QColor muted() const { return color("muted", "#6c6c6c"); }
    QColor warning() const { return color("yellow", "#f9cc6c"); }
    QColor critical() const { return color("red", "#fd6883"); }
    QColor background() const { return color("darker_background", light() ? "#e6e6e6" : "#141414"); }
    QColor halo() const;
    int radius() const { return m_radius; }

signals:
    void changed();

private:
    QColor color(const char *key, const char *fallback) const;
    void reload();
    void refreshRounding();

    QString m_directory;
    QVariantMap m_colors;
    QString m_name;
    int m_radius = 0;
    bool m_askHyprland = false;
    QFileSystemWatcher m_watcher;
    QTimer m_debounce;
    QProcess m_rounding;
};
