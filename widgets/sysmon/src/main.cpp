#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLockFile>
#include <QStandardPaths>
#include <cstdio>
#include <cstring>

#include "config.h"
#include "metrics.h"
#include "theme.h"
#include "widgetwindow.h"

namespace {

const char *usage =
    "Usage: sysmon <command>\n"
    "\n"
    "A system monitor widget for the Omarchy desktop: CPU, memory and disk use,\n"
    "in the colors of the current theme.\n"
    "\n"
    "  daemon                          Run the widget (started by Hyprland)\n"
    "  show | hide | toggle            Show or hide the widget\n"
    "  status                          Print whether the widget is running and visible\n"
    "  drag                            Drag mode: the widget comes above every window\n"
    "                                  with an accent border; drag it from anywhere\n"
    "  drag done                       Keep the new place and fix the widget there\n"
    "                                  (same as the check button; turns lock on)\n"
    "\n"
    "Settings (run without a value to print the current one):\n"
    "  layer desktop|overlay           desktop: on the wallpaper, under every window\n"
    "                                  overlay: always on top of every window\n"
    "  style hud|rings|leds|strip      Look of the widget:\n"
    "                                    hud   thin bars with scale marks\n"
    "                                    rings concentric gauges\n"
    "                                    leds  segmented bars\n"
    "                                    strip one row with 60-second history\n"
    "  size <50-300>|bigger|smaller    Scale in percent (bigger/smaller step 10)\n"
    "  position <corner>               top-left, top-right, bottom-left,\n"
    "                                  bottom-right, top, bottom\n"
    "  offset <x> <y>                  Distance in pixels from that corner\n"
    "  glass on|off                    Translucent backdrop (blurred when Hyprland blur is on)\n"
    "  lock on|off                     Click-through: no dragging, no buttons\n"
    "  monitor <name>|auto             Monitor to show on (see hyprctl monitors)\n"
    "  disk <path>                     Filesystem to measure (default /)\n"
    "  interval <500-10000>            Refresh time in milliseconds\n"
    "\n"
    "  config [--json]                 Print every setting\n"
    "  reset                           Restore the default settings\n"
    "  help                            Show this help\n"
    "\n"
    "To move the widget: sysmon drag, drag it, then sysmon drag done (or click\n"
    "its check button). With lock off it can also be dragged by its grip on\n"
    "hover; the pin button switches between desktop and overlay.\n"
    "Settings live in ~/.config/sysmon/sysmon.conf.\n";

const QStringList settingNames = {
    QStringLiteral("layer"), QStringLiteral("style"), QStringLiteral("size"), QStringLiteral("position"),
    QStringLiteral("offset"), QStringLiteral("glass"), QStringLiteral("lock"), QStringLiteral("monitor"),
    QStringLiteral("disk"), QStringLiteral("interval"),
};

QString lockPath()
{
    QString dir = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (dir.isEmpty())
        dir = QDir::tempPath();
    return dir + QStringLiteral("/sysmon.lock");
}

bool daemonRunning()
{
    QLockFile lock(lockPath());
    lock.setStaleLockTime(0);
    if (lock.tryLock(0)) {
        lock.unlock();
        return false;
    }
    return true;
}

// One line of the settings file for `name`, without the key.
QString currentValue(const Settings &s, const QString &name)
{
    for (const QByteArray &line : Config::serialize(s).split('\n'))
        if (line.startsWith(name.toUtf8() + '='))
            return QString::fromUtf8(line.mid(name.size() + 1));
    return {};
}

QJsonObject toJson(const Settings &s)
{
    return {
        {QStringLiteral("visible"), s.visible}, {QStringLiteral("layer"), s.layer},
        {QStringLiteral("style"), s.style}, {QStringLiteral("size"), s.size},
        {QStringLiteral("position"), s.position}, {QStringLiteral("offset_x"), s.offsetX},
        {QStringLiteral("offset_y"), s.offsetY}, {QStringLiteral("glass"), s.glass},
        {QStringLiteral("lock"), s.lock}, {QStringLiteral("drag"), s.drag},
        {QStringLiteral("monitor"), s.monitor},
        {QStringLiteral("disk"), s.disk}, {QStringLiteral("interval"), s.interval},
        {QStringLiteral("running"), daemonRunning()},
    };
}

int fail(const QString &message)
{
    std::fprintf(stderr, "sysmon: %s\n", qPrintable(message));
    return 1;
}

int save(const Settings &s)
{
    QString error;
    if (!Config::save(Config::defaultPath(), s, &error))
        return fail(error);
    return 0;
}

int runDaemon(int argc, char *argv[])
{
    // Only one widget per session; Hyprland starts it, and a manual run while
    // it is up should not draw a second copy.
    QLockFile lock(lockPath());
    lock.setStaleLockTime(0);
    if (!lock.tryLock(0)) {
        std::fprintf(stderr, "sysmon: the widget is already running\n");
        return 0;
    }

    // Without a Wayland display Qt does not return an error: it aborts with a
    // core dump. That happens in shells that know about Hyprland but lost
    // WAYLAND_DISPLAY (new tmux panes, ssh), so check first and say why.
    // Layer shell exists only on Wayland, so never fall back to X11 either.
    const QString display = qEnvironmentVariable("WAYLAND_DISPLAY");
    const QString socket = display.startsWith(QLatin1Char('/')) ? display
        : QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QLatin1Char('/') + display;
    if (display.isEmpty() || !QFileInfo::exists(socket))
        return fail(QStringLiteral("no Wayland display in this shell (WAYLAND_DISPLAY%1). "
                                   "Run it from a terminal of your Hyprland session, or log in again; Hyprland starts it.")
                        .arg(display.isEmpty() ? QStringLiteral(" is not set") : QStringLiteral("=%1 has no socket").arg(display)));
    qputenv("QT_QPA_PLATFORM", "wayland");

    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("sysmon"));
    app.setDesktopFileName(QStringLiteral("sysmon"));

    ConfigWatcher config(Config::defaultPath());
    if (!QFileInfo::exists(config.path()))
        Config::save(config.path(), config.settings());
    // Drag mode is for one session of moving; never come back in it after a
    // restart or login, floating above every window.
    if (config.settings().drag) {
        Settings s = config.settings();
        s.drag = false;
        config.store(s);
    }
    Metrics metrics;
    Theme theme;
    WidgetWindow window(&config, &metrics, &theme);
    if (!window.error().isEmpty())
        return fail(window.error());
    return app.exec();
}

int runCommand(const QString &command, const QStringList &args)
{
    const QString path = Config::defaultPath();
    Settings s = Config::load(path);

    if (command == QLatin1String("show") || command == QLatin1String("hide") || command == QLatin1String("toggle")) {
        s.visible = command == QLatin1String("show") || (command == QLatin1String("toggle") && !s.visible);
        const int code = save(s);
        if (code == 0 && !daemonRunning())
            std::fprintf(stderr, "sysmon: saved, but the widget is not running. Start it with: setsid -f sysmon daemon\n");
        return code;
    }
    if (command == QLatin1String("drag")) {
        const QString action = args.value(0, QStringLiteral("on"));
        if (action == QLatin1String("on") || action == QLatin1String("start")) {
            s.drag = true;
        } else if (action == QLatin1String("done") || action == QLatin1String("off") || action == QLatin1String("stop")) {
            // Done means placed: fix it there so it no longer catches clicks.
            s.drag = false;
            s.lock = true;
        } else {
            return fail(QStringLiteral("drag takes no value, or done (see sysmon help)"));
        }
        const int code = save(s);
        if (code == 0 && s.drag && !daemonRunning())
            std::fprintf(stderr, "sysmon: saved, but the widget is not running. Start it with: setsid -f sysmon daemon\n");
        if (code == 0 && s.drag)
            std::printf("Drag the widget to its place, then run: sysmon drag done (or click its check button)\n");
        return code;
    }
    if (command == QLatin1String("status")) {
        std::printf("%s, %s, %s layer%s%s\n", daemonRunning() ? "running" : "stopped",
                    s.visible ? "visible" : "hidden", qPrintable(s.layer),
                    s.lock ? ", locked" : "", s.drag ? ", drag mode" : "");
        return 0;
    }
    if (command == QLatin1String("config")) {
        if (args.value(0) == QLatin1String("--json"))
            std::fputs(QJsonDocument(toJson(s)).toJson(QJsonDocument::Indented).constData(), stdout);
        else
            std::fputs(Config::serialize(s).constData(), stdout);
        return 0;
    }
    if (command == QLatin1String("reset"))
        return save(Settings());
    if (settingNames.contains(command)) {
        if (args.isEmpty()) {
            std::printf("%s\n", qPrintable(currentValue(s, command)));
            return 0;
        }
        const QString error = Config::apply(s, command, args);
        if (!error.isEmpty())
            return fail(error);
        if (command == QLatin1String("size") && (args[0] == QLatin1String("bigger") || args[0] == QLatin1String("smaller")))
            std::printf("size %d\n", s.size);
        return save(s);
    }
    return fail(QStringLiteral("unknown command: %1 (see sysmon help)").arg(command));
}

} // namespace

int main(int argc, char *argv[])
{
    if (argc < 2) {
        std::fputs(usage, stderr);
        return 1;
    }
    const char *command = argv[1];
    if (!std::strcmp(command, "help") || !std::strcmp(command, "-h") || !std::strcmp(command, "--help")) {
        std::fputs(usage, stdout);
        return 0;
    }
    if (!std::strcmp(command, "daemon"))
        return runDaemon(argc, argv);

    // Settings commands need no display, so they work from any terminal or script.
    QCoreApplication app(argc, argv);
    QStringList args;
    for (int i = 2; i < argc; ++i)
        args << QString::fromLocal8Bit(argv[i]);
    return runCommand(QString::fromLocal8Bit(command), args);
}
