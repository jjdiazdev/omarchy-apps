#pragma once

#include <QObject>
#include <QTimer>
#include <QVariantList>

// Reads CPU, memory and disk use from the kernel and publishes it to QML.
// The parsers take text so tests can feed them fixtures instead of /proc.
class Metrics : public QObject {
    Q_OBJECT
    Q_PROPERTY(double cpuPercent READ cpuPercent NOTIFY changed)
    Q_PROPERTY(int cpuThreads READ cpuThreads NOTIFY changed)
    Q_PROPERTY(int cpuBusyThreads READ cpuBusyThreads NOTIFY changed)
    Q_PROPERTY(double cpuGhz READ cpuGhz NOTIFY changed)
    Q_PROPERTY(double memUsedGiB READ memUsedGiB NOTIFY changed)
    Q_PROPERTY(double memTotalGiB READ memTotalGiB NOTIFY changed)
    Q_PROPERTY(double memPercent READ memPercent NOTIFY changed)
    Q_PROPERTY(double diskUsedGiB READ diskUsedGiB NOTIFY changed)
    Q_PROPERTY(double diskTotalGiB READ diskTotalGiB NOTIFY changed)
    Q_PROPERTY(double diskFreeGiB READ diskFreeGiB NOTIFY changed)
    Q_PROPERTY(double diskPercent READ diskPercent NOTIFY changed)
    Q_PROPERTY(QString diskPath READ diskPath NOTIFY changed)
    Q_PROPERTY(QString diskError READ diskError NOTIFY changed)
    Q_PROPERTY(QVariantList cpuHistory READ cpuHistory NOTIFY changed)
    Q_PROPERTY(QVariantList memHistory READ memHistory NOTIFY changed)

public:
    static constexpr int HistoryLength = 60;

    struct CpuTimes {
        quint64 busy = 0;
        quint64 total = 0;
    };
    struct Memory {
        quint64 totalKiB = 0;
        quint64 availableKiB = 0;
    };
    struct Disk {
        quint64 totalBytes = 0;
        quint64 usedBytes = 0;
        quint64 freeBytes = 0; // available to normal users, like df
        bool ok = false;
    };

    // Aggregate "cpu" line of /proc/stat. iowait counts as idle, like top.
    static CpuTimes parseCpuTimes(const QByteArray &procStat);
    static int countThreads(const QByteArray &procStat);
    static double cpuPercentBetween(const CpuTimes &before, const CpuTimes &after);
    static Memory parseMemory(const QByteArray &procMeminfo);
    static Disk readDisk(const QString &path);

    explicit Metrics(QObject *parent = nullptr);

    void setInterval(int ms);
    void setDiskPath(const QString &path);
    void sample();

    double cpuPercent() const { return m_cpuPercent; }
    int cpuThreads() const { return m_threads; }
    int cpuBusyThreads() const;
    double cpuGhz() const { return m_ghz; }
    double memUsedGiB() const;
    double memTotalGiB() const;
    double memPercent() const;
    double diskUsedGiB() const;
    double diskTotalGiB() const;
    double diskFreeGiB() const;
    double diskPercent() const;
    QString diskPath() const { return m_diskPath; }
    QString diskError() const { return m_disk.ok ? QString() : QStringLiteral("cannot read %1").arg(m_diskPath); }
    QVariantList cpuHistory() const { return m_cpuHistory; }
    QVariantList memHistory() const { return m_memHistory; }

signals:
    void changed();

private:
    double readGhz() const;
    static void push(QVariantList &history, double value);

    QTimer m_timer;
    CpuTimes m_lastCpu;
    double m_cpuPercent = 0;
    int m_threads = 1;
    double m_ghz = 0;
    Memory m_mem;
    QString m_diskPath = QStringLiteral("/");
    Disk m_disk;
    int m_diskTick = 0;
    QVariantList m_cpuHistory;
    QVariantList m_memHistory;
};
