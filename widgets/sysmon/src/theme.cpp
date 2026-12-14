#include "theme.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegularExpression>
#include <QStandardPaths>

Theme::Theme(const QString &directory, QObject *parent)
    : QObject(parent),
      m_directory(directory.isEmpty() ? QDir::homePath() + QStringLiteral("/.local/state/omarchy/current") : directory),
      // Tests pass a fixture directory; only the real theme asks the compositor.
      m_askHyprland(directory.isEmpty() && !qEnvironmentVariableIsEmpty("HYPRLAND_INSTANCE_SIGNATURE"))
{
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(120);
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, [this] { m_debounce.start(); });
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, [this] { m_debounce.start(); });
    connect(&m_debounce, &QTimer::timeout, this, &Theme::reload);
    connect(&m_rounding, &QProcess::finished, this, [this](int code, QProcess::ExitStatus status) {
        const auto value = QJsonDocument::fromJson(m_rounding.readAllStandardOutput()).object().value(QStringLiteral("int"));
        if (code == 0 && status == QProcess::NormalExit && value.isDouble() && value.toInt() >= 0 && value.toInt() != m_radius) {
            m_radius = value.toInt();
            emit changed();
        }
    });
    reload();
}

QVariantMap Theme::parseColors(const QByteArray &toml)
{
    // colors.toml is flat `key = "value"` pairs, so a full TOML parser is not needed.
    static const QRegularExpression pair(QStringLiteral("^\\s*([A-Za-z0-9_]+)\\s*=\\s*\"([^\"]*)\""));
    QVariantMap colors;
    for (const QByteArray &line : toml.split('\n')) {
        const auto match = pair.match(QString::fromUtf8(line));
        if (match.hasMatch())
            colors.insert(match.captured(1), match.captured(2));
    }
    return colors;
}

bool Theme::light() const
{
    if (m_colors.value(QStringLiteral("mode")).toString() == QLatin1String("light"))
        return true;
    // Older themes have no `mode`; judge by the background instead.
    return !m_colors.contains(QStringLiteral("mode")) && color("background", "#000000").lightnessF() > 0.6;
}

QColor Theme::color(const char *key, const char *fallback) const
{
    const QColor c(m_colors.value(QString::fromLatin1(key)).toString());
    return c.isValid() ? c : QColor(QString::fromLatin1(fallback));
}

QColor Theme::halo() const
{
    // A soft outline behind text keeps it legible over any wallpaper.
    return light() ? QColor(255, 255, 255, 190) : QColor(0, 0, 0, 150);
}

void Theme::reload()
{
    const QString themeDir = m_directory + QStringLiteral("/theme");
    const QString colorsFile = themeDir + QStringLiteral("/colors.toml");

    // Re-arm: a theme switch replaces these paths, which drops them from the watcher.
    if (!m_watcher.files().isEmpty())
        m_watcher.removePaths(m_watcher.files());
    if (!m_watcher.directories().isEmpty())
        m_watcher.removePaths(m_watcher.directories());
    for (const QString &path : {m_directory, themeDir, colorsFile, m_directory + QStringLiteral("/theme.name")})
        if (QFileInfo::exists(path))
            m_watcher.addPath(path);

    QFile file(colorsFile);
    QVariantMap next = file.open(QIODevice::ReadOnly) ? parseColors(file.readAll()) : QVariantMap();
    QFile nameFile(m_directory + QStringLiteral("/theme.name"));
    const QString name = nameFile.open(QIODevice::ReadOnly) ? QString::fromUtf8(nameFile.readAll()).trimmed() : QString();

    if (next != m_colors || name != m_name) {
        m_colors = next;
        m_name = name;
        emit changed();
    }
    refreshRounding();
}

void Theme::refreshRounding()
{
    // Corners follow Hyprland's effective rounding, which themes can change.
    if (!m_askHyprland || m_rounding.state() != QProcess::NotRunning)
        return;
    const QString hyprctl = QStandardPaths::findExecutable(QStringLiteral("hyprctl"));
    if (!hyprctl.isEmpty())
        m_rounding.start(hyprctl, {QStringLiteral("getoption"), QStringLiteral("decoration:rounding"), QStringLiteral("-j")});
}
