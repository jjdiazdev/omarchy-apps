#include "config.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QSaveFile>
#include <QStandardPaths>

bool Settings::operator==(const Settings &o) const
{
    return visible == o.visible && layer == o.layer && style == o.style && size == o.size
        && position == o.position && offsetX == o.offsetX && offsetY == o.offsetY
        && glass == o.glass && lock == o.lock && drag == o.drag && monitor == o.monitor && disk == o.disk
        && interval == o.interval;
}

namespace Config {

QStringList layers() { return {QStringLiteral("desktop"), QStringLiteral("overlay")}; }
QStringList styles() { return {QStringLiteral("hud"), QStringLiteral("rings"), QStringLiteral("leds"), QStringLiteral("strip")}; }
QStringList positions()
{
    return {QStringLiteral("top-left"), QStringLiteral("top-right"), QStringLiteral("bottom-left"),
            QStringLiteral("bottom-right"), QStringLiteral("top"), QStringLiteral("bottom")};
}

QString defaultPath()
{
    QString base = qEnvironmentVariable("XDG_CONFIG_HOME");
    if (base.isEmpty())
        base = QDir::homePath() + QStringLiteral("/.config");
    return base + QStringLiteral("/sysmon/sysmon.conf");
}

namespace {

bool parseBool(const QString &value, bool *ok)
{
    const QString v = value.trimmed().toLower();
    *ok = true;
    if (v == QLatin1String("on") || v == QLatin1String("true") || v == QLatin1String("yes") || v == QLatin1String("1"))
        return true;
    if (v == QLatin1String("off") || v == QLatin1String("false") || v == QLatin1String("no") || v == QLatin1String("0"))
        return false;
    *ok = false;
    return false;
}

QString onOff(bool value) { return value ? QStringLiteral("on") : QStringLiteral("off"); }

QString choiceError(const QString &name, const QStringList &choices)
{
    return QStringLiteral("%1 must be one of: %2").arg(name, choices.join(QStringLiteral(", ")));
}

QString intError(const QString &name, int min, int max)
{
    return QStringLiteral("%1 must be a whole number from %2 to %3").arg(name).arg(min).arg(max);
}

} // namespace

QString apply(Settings &s, const QString &name, const QStringList &values)
{
    const QString value = values.value(0).trimmed();
    if (values.isEmpty() || value.isEmpty())
        return QStringLiteral("%1 needs a value").arg(name);

    if (name == QLatin1String("visible") || name == QLatin1String("glass") || name == QLatin1String("lock")
        || name == QLatin1String("drag")) {
        bool ok = false;
        const bool b = parseBool(value, &ok);
        if (!ok)
            return QStringLiteral("%1 must be on or off").arg(name);
        if (name == QLatin1String("visible"))
            s.visible = b;
        else if (name == QLatin1String("glass"))
            s.glass = b;
        else if (name == QLatin1String("lock"))
            s.lock = b;
        else
            s.drag = b;
        return {};
    }
    if (name == QLatin1String("layer")) {
        if (!layers().contains(value))
            return choiceError(name, layers());
        s.layer = value;
        return {};
    }
    if (name == QLatin1String("style")) {
        if (!styles().contains(value))
            return choiceError(name, styles());
        s.style = value;
        return {};
    }
    if (name == QLatin1String("position")) {
        if (!positions().contains(value))
            return choiceError(name, positions());
        s.position = value;
        return {};
    }
    if (name == QLatin1String("size")) {
        int size = s.size;
        if (value == QLatin1String("bigger"))
            size = s.size + SizeStep;
        else if (value == QLatin1String("smaller"))
            size = s.size - SizeStep;
        else {
            bool ok = false;
            size = QString(value).remove(QLatin1Char('%')).toInt(&ok);
            if (!ok || size < MinSize || size > MaxSize)
                return intError(name, MinSize, MaxSize) + QStringLiteral(", or bigger / smaller");
        }
        s.size = qBound(MinSize, size, MaxSize);
        return {};
    }
    if (name == QLatin1String("offset")) {
        // The file stores "x y" in one value; the CLI passes two arguments.
        QStringList parts = values.size() >= 2 ? values : value.split(QLatin1Char(' '), Qt::SkipEmptyParts);
        bool okX = false, okY = false;
        const int x = parts.value(0).toInt(&okX), y = parts.value(1).toInt(&okY);
        if (parts.size() != 2 || !okX || !okY || x < 0 || y < 0 || x > 20000 || y > 20000)
            return QStringLiteral("offset needs two whole numbers of pixels, 0 or more: X Y");
        s.offsetX = x;
        s.offsetY = y;
        return {};
    }
    if (name == QLatin1String("monitor")) {
        s.monitor = value;
        return {};
    }
    if (name == QLatin1String("disk")) {
        if (!value.startsWith(QLatin1Char('/')))
            return QStringLiteral("disk must be an absolute path, such as / or /home");
        s.disk = QDir::cleanPath(value);
        return {};
    }
    if (name == QLatin1String("interval")) {
        bool ok = false;
        const int ms = value.toInt(&ok);
        if (!ok || ms < MinInterval || ms > MaxInterval)
            return intError(name, MinInterval, MaxInterval);
        s.interval = ms;
        return {};
    }
    return QStringLiteral("unknown setting: %1").arg(name);
}

Settings parse(const QByteArray &text)
{
    Settings s;
    for (const QByteArray &raw : text.split('\n')) {
        const QString line = QString::fromUtf8(raw).trimmed();
        if (line.isEmpty() || line.startsWith(QLatin1Char('#')))
            continue;
        const int eq = line.indexOf(QLatin1Char('='));
        if (eq <= 0)
            continue;
        Settings candidate = s;
        if (apply(candidate, line.left(eq).trimmed(), {line.mid(eq + 1).trimmed()}).isEmpty())
            s = candidate;
    }
    return s;
}

QByteArray serialize(const Settings &s)
{
    QString out;
    out += QStringLiteral("# sysmon settings. Change them with `sysmon <setting> <value>`\n"
                          "# (see `sysmon help`) or edit this file; the widget reloads it at once.\n");
    out += QStringLiteral("visible=%1\n").arg(onOff(s.visible));
    out += QStringLiteral("layer=%1\n").arg(s.layer);
    out += QStringLiteral("style=%1\n").arg(s.style);
    out += QStringLiteral("size=%1\n").arg(s.size);
    out += QStringLiteral("position=%1\n").arg(s.position);
    out += QStringLiteral("offset=%1 %2\n").arg(s.offsetX).arg(s.offsetY);
    out += QStringLiteral("glass=%1\n").arg(onOff(s.glass));
    out += QStringLiteral("lock=%1\n").arg(onOff(s.lock));
    out += QStringLiteral("drag=%1\n").arg(onOff(s.drag));
    out += QStringLiteral("monitor=%1\n").arg(s.monitor);
    out += QStringLiteral("disk=%1\n").arg(s.disk);
    out += QStringLiteral("interval=%1\n").arg(s.interval);
    return out.toUtf8();
}

Settings load(const QString &path)
{
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly))
        return Settings();
    return parse(file.readAll());
}

bool save(const QString &path, const Settings &settings, QString *error)
{
    QDir().mkpath(QFileInfo(path).absolutePath());
    QSaveFile file(path);
    if (!file.open(QIODevice::WriteOnly) || file.write(serialize(settings)) < 0 || !file.commit()) {
        if (error)
            *error = QStringLiteral("cannot write %1: %2").arg(path, file.errorString());
        return false;
    }
    return true;
}

} // namespace Config

ConfigWatcher::ConfigWatcher(const QString &path, QObject *parent)
    : QObject(parent), m_path(path), m_settings(Config::load(path))
{
    QDir().mkpath(QFileInfo(path).absolutePath());
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(60);
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, [this] { m_debounce.start(); });
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, [this] { m_debounce.start(); });
    connect(&m_debounce, &QTimer::timeout, this, &ConfigWatcher::reload);
    rearm();
}

void ConfigWatcher::rearm()
{
    const QString dir = QFileInfo(m_path).absolutePath();
    if (!m_watcher.directories().contains(dir))
        m_watcher.addPath(dir);
    if (QFileInfo::exists(m_path) && !m_watcher.files().contains(m_path))
        m_watcher.addPath(m_path);
}

void ConfigWatcher::reload()
{
    rearm();
    const Settings next = Config::load(m_path);
    if (next == m_settings)
        return;
    const Settings previous = m_settings;
    m_settings = next;
    emit changed(previous);
}

void ConfigWatcher::store(const Settings &settings)
{
    if (settings == m_settings)
        return;
    const Settings previous = m_settings;
    m_settings = settings;
    Config::save(m_path, settings);
    emit changed(previous);
}
