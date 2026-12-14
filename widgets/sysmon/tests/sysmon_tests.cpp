#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>

#include "config.h"
#include "metrics.h"
#include "theme.h"

class SysmonTests : public QObject
{
    Q_OBJECT

private slots:
    void cpuPercentComesFromTheAggregateLine()
    {
        const QByteArray before = "cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 50 0 50 350 50 0 0 0 0 0\ncpu1 50 0 50 350 50 0 0 0 0 0\n";
        const QByteArray after = "cpu  200 0 200 1300 300 0 0 0 0 0\ncpu0 1 0 0 0\ncpu1 1 0 0 0\n";
        const auto a = Metrics::parseCpuTimes(before);
        const auto b = Metrics::parseCpuTimes(after);
        QCOMPARE(a.total, quint64(1000));
        QCOMPARE(a.busy, quint64(200));
        // 200 busy out of 1000 more ticks; iowait counts as idle.
        QCOMPARE(Metrics::cpuPercentBetween(a, b), 20.0);
        QCOMPARE(Metrics::countThreads(before), 2);
    }

    void cpuPercentIsZeroWhenCountersGoBackwards()
    {
        QCOMPARE(Metrics::cpuPercentBetween({10, 100}, {5, 50}), 0.0);
    }

    void memoryUsesMemAvailable()
    {
        const auto mem = Metrics::parseMemory("MemTotal:       32000000 kB\nMemFree:  1000 kB\nMemAvailable:   20000000 kB\n");
        QCOMPARE(mem.totalKiB, quint64(32000000));
        QCOMPARE(mem.availableKiB, quint64(20000000));
    }

    void diskReadsTheRootFilesystem()
    {
        const auto disk = Metrics::readDisk(QStringLiteral("/"));
        QVERIFY(disk.ok);
        QVERIFY(disk.totalBytes > 0);
        QVERIFY(disk.usedBytes + disk.freeBytes <= disk.totalBytes);
        QVERIFY(!Metrics::readDisk(QStringLiteral("/no/such/path")).ok);
    }

    void defaultsSurviveARoundTrip()
    {
        const Settings defaults;
        QCOMPARE(Config::parse(Config::serialize(defaults)), defaults);
    }

    void everySettingRoundTrips()
    {
        Settings s;
        QVERIFY(Config::apply(s, "layer", {"overlay"}).isEmpty());
        QVERIFY(Config::apply(s, "style", {"strip"}).isEmpty());
        QVERIFY(Config::apply(s, "size", {"150"}).isEmpty());
        QVERIFY(Config::apply(s, "position", {"bottom"}).isEmpty());
        QVERIFY(Config::apply(s, "offset", {"10", "40"}).isEmpty());
        QVERIFY(Config::apply(s, "glass", {"on"}).isEmpty());
        QVERIFY(Config::apply(s, "lock", {"on"}).isEmpty());
        QVERIFY(Config::apply(s, "monitor", {"DP-1"}).isEmpty());
        QVERIFY(Config::apply(s, "disk", {"/home/"}).isEmpty());
        QVERIFY(Config::apply(s, "interval", {"2000"}).isEmpty());
        QVERIFY(Config::apply(s, "visible", {"off"}).isEmpty());
        QVERIFY(Config::apply(s, "drag", {"on"}).isEmpty());
        const Settings back = Config::parse(Config::serialize(s));
        QCOMPARE(back, s);
        QCOMPARE(back.disk, QStringLiteral("/home"));
        QCOMPARE(back.offsetX, 10);
        QCOMPARE(back.offsetY, 40);
        QVERIFY(back.drag);
    }

    void invalidValuesAreRejectedWithAMessage()
    {
        Settings s;
        QVERIFY(Config::apply(s, "layer", {"top"}).contains("desktop, overlay"));
        QVERIFY(Config::apply(s, "style", {"pie"}).contains("hud, rings, leds, strip"));
        QVERIFY(!Config::apply(s, "size", {"20"}).isEmpty());
        QVERIFY(!Config::apply(s, "size", {"abc"}).isEmpty());
        QVERIFY(!Config::apply(s, "offset", {"10"}).isEmpty());
        QVERIFY(!Config::apply(s, "offset", {"-1", "2"}).isEmpty());
        QVERIFY(!Config::apply(s, "glass", {"maybe"}).isEmpty());
        QVERIFY(!Config::apply(s, "disk", {"home"}).isEmpty());
        QVERIFY(!Config::apply(s, "interval", {"10"}).isEmpty());
        QVERIFY(!Config::apply(s, "colour", {"red"}).isEmpty());
        QCOMPARE(s, Settings());
    }

    void sizeStepsStayInRange()
    {
        Settings s;
        s.size = 295;
        QVERIFY(Config::apply(s, "size", {"bigger"}).isEmpty());
        QCOMPARE(s.size, Config::MaxSize);
        s.size = 55;
        QVERIFY(Config::apply(s, "size", {"smaller"}).isEmpty());
        QCOMPARE(s.size, Config::MinSize);
        QVERIFY(Config::apply(s, "size", {"120%"}).isEmpty());
        QCOMPARE(s.size, 120);
    }

    void aBrokenFileKeepsDefaults()
    {
        const Settings s = Config::parse("# comment\nstyle=pie\nsize=9000\nnonsense\nlayer = overlay\n");
        QCOMPARE(s.style, QStringLiteral("hud"));
        QCOMPARE(s.size, 100);
        QCOMPARE(s.layer, QStringLiteral("overlay"));
    }

    void saveIsReadBackAndWatched()
    {
        QTemporaryDir dir;
        const QString path = dir.filePath("sysmon/sysmon.conf");
        Settings s;
        s.style = "rings";
        QVERIFY(Config::save(path, s));
        QCOMPARE(Config::load(path).style, QStringLiteral("rings"));

        ConfigWatcher watcher(path);
        QSignalSpy spy(&watcher, &ConfigWatcher::changed);
        s.style = "leds";
        QVERIFY(Config::save(path, s));
        QVERIFY(spy.wait(2000));
        QCOMPARE(watcher.settings().style, QStringLiteral("leds"));
        // A second save replaces the file again; the watcher must still see it.
        s.size = 200;
        QVERIFY(Config::save(path, s));
        QTRY_COMPARE_WITH_TIMEOUT(watcher.settings().size, 200, 2000);
    }

    void themeReadsEveryColorAndFollowsSwitches()
    {
        QTemporaryDir dir;
        QDir().mkpath(dir.filePath("theme"));
        auto write = [&](const QByteArray &text, const QByteArray &name) {
            QFile colors(dir.filePath("theme/colors.toml"));
            QVERIFY(colors.open(QIODevice::WriteOnly));
            colors.write(text);
            colors.close();
            QFile n(dir.filePath("theme.name"));
            QVERIFY(n.open(QIODevice::WriteOnly));
            n.write(name);
        };
        write("mode = \"dark\"\naccent = \"#f38d70\"\nred = \"#fd6883\"\n", "ristretto\n");

        Theme theme(dir.path());
        QCOMPARE(theme.accent(), QColor("#f38d70"));
        QCOMPARE(theme.critical(), QColor("#fd6883"));
        QCOMPARE(theme.name(), QStringLiteral("ristretto"));
        QVERIFY(!theme.light());
        // Missing keys fall back rather than turning black.
        QVERIFY(theme.warning().isValid());

        QSignalSpy spy(&theme, &Theme::changed);
        write("mode = \"light\"\naccent = \"#1e66f5\"\n", "catppuccin-latte\n");
        QVERIFY(spy.wait(2000));
        QTRY_COMPARE_WITH_TIMEOUT(theme.accent(), QColor("#1e66f5"), 2000);
        QVERIFY(theme.light());
    }
};

QTEST_GUILESS_MAIN(SysmonTests)
#include "sysmon_tests.moc"
