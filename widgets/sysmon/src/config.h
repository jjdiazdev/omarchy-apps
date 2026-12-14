#pragma once

#include <QFileSystemWatcher>
#include <QObject>
#include <QString>
#include <QTimer>

// Every user setting of the widget. The CLI writes them and the daemon
// watches the file, so a command changes the running widget at once.
struct Settings {
    bool visible = true;
    QString layer = QStringLiteral("desktop");      // desktop | overlay
    QString style = QStringLiteral("hud");          // hud | rings | leds | strip
    int size = 100;                                  // percent, 50-300
    QString position = QStringLiteral("top-right"); // see Config::positions()
    int offsetX = 24;
    int offsetY = 24;
    bool glass = false;
    bool lock = false;
    bool drag = false;                               // moving with the mouse; see `sysmon drag`
    QString monitor = QStringLiteral("auto");
    QString disk = QStringLiteral("/");
    int interval = 1000;                             // milliseconds

    bool operator==(const Settings &other) const;
    bool operator!=(const Settings &other) const { return !(*this == other); }
};

namespace Config {

constexpr int MinSize = 50;
constexpr int MaxSize = 300;
constexpr int SizeStep = 10;
constexpr int MinInterval = 500;
constexpr int MaxInterval = 10000;

QStringList layers();
QStringList styles();
QStringList positions();

// $XDG_CONFIG_HOME/sysmon/sysmon.conf, or ~/.config/sysmon/sysmon.conf.
QString defaultPath();

// Reads key=value lines. Unknown keys and invalid values keep their defaults,
// so a hand-edited file can never stop the widget from starting.
Settings parse(const QByteArray &text);
QByteArray serialize(const Settings &settings);

Settings load(const QString &path);
// Writes beside the target and renames it, so the daemon never reads half a file.
bool save(const QString &path, const Settings &settings, QString *error = nullptr);

// Applies one `name value...` setting. Returns an empty string on success,
// otherwise a message for the user.
QString apply(Settings &settings, const QString &name, const QStringList &values);

} // namespace Config

// Watches the settings file. A save replaces the file, which drops it from
// QFileSystemWatcher, so the directory is watched too and the file re-armed.
class ConfigWatcher : public QObject {
    Q_OBJECT

public:
    explicit ConfigWatcher(const QString &path, QObject *parent = nullptr);

    const Settings &settings() const { return m_settings; }
    QString path() const { return m_path; }
    // Saves a change made by the widget itself, such as a drag.
    void store(const Settings &settings);

signals:
    void changed(const Settings &previous);

private:
    void rearm();
    void reload();

    QString m_path;
    Settings m_settings;
    QFileSystemWatcher m_watcher;
    QTimer m_debounce;
};
