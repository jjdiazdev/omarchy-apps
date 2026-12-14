#include "metrics.h"

#include <QDir>
#include <QFile>
#include <sys/statvfs.h>

namespace {

constexpr double KiBPerGiB = 1024.0 * 1024.0;
constexpr double BytesPerGiB = 1024.0 * 1024.0 * 1024.0;

QByteArray readFile(const QString &path)
{
    QFile file(path);
    // /proc files report size 0, so read until the end instead of by size.
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

} // namespace

Metrics::CpuTimes Metrics::parseCpuTimes(const QByteArray &procStat)
{
    CpuTimes times;
    for (const QByteArray &line : procStat.split('\n')) {
        if (!line.startsWith("cpu "))
            continue;
        const QList<QByteArray> fields = line.simplified().split(' ');
        // user nice system idle iowait irq softirq steal (guest is already in user).
        quint64 values[8] = {};
        for (int i = 0; i < 8 && i + 1 < fields.size(); ++i)
            values[i] = fields[i + 1].toULongLong();
        const quint64 idle = values[3] + values[4];
        quint64 total = 0;
        for (quint64 v : values)
            total += v;
        times.total = total;
        times.busy = total - idle;
        break;
    }
    return times;
}

int Metrics::countThreads(const QByteArray &procStat)
{
    int count = 0;
    for (const QByteArray &line : procStat.split('\n'))
        if (line.startsWith("cpu") && line.size() > 3 && line[3] >= '0' && line[3] <= '9')
            ++count;
    return qMax(1, count);
}

double Metrics::cpuPercentBetween(const CpuTimes &before, const CpuTimes &after)
{
    if (after.total <= before.total || after.busy < before.busy)
        return 0;
    const double total = double(after.total - before.total);
    return qBound(0.0, 100.0 * double(after.busy - before.busy) / total, 100.0);
}

Metrics::Memory Metrics::parseMemory(const QByteArray &procMeminfo)
{
    Memory mem;
    for (const QByteArray &line : procMeminfo.split('\n')) {
        const QList<QByteArray> fields = line.simplified().split(' ');
        if (fields.size() < 2)
            continue;
        if (fields[0] == "MemTotal:")
            mem.totalKiB = fields[1].toULongLong();
        else if (fields[0] == "MemAvailable:")
            mem.availableKiB = fields[1].toULongLong();
    }
    if (mem.availableKiB > mem.totalKiB)
        mem.availableKiB = mem.totalKiB;
    return mem;
}

Metrics::Disk Metrics::readDisk(const QString &path)
{
    Disk disk;
    struct statvfs fs;
    if (statvfs(QFile::encodeName(path).constData(), &fs) != 0 || fs.f_blocks == 0)
        return disk;
    const quint64 unit = fs.f_frsize ? fs.f_frsize : fs.f_bsize;
    // Like df: used is what is gone, and the percentage leaves out the
    // blocks reserved for root, so 100 % means a normal user cannot write.
    disk.usedBytes = quint64(fs.f_blocks - fs.f_bfree) * unit;
    disk.freeBytes = quint64(fs.f_bavail) * unit;
    disk.totalBytes = quint64(fs.f_blocks) * unit;
    disk.ok = true;
    return disk;
}

Metrics::Metrics(QObject *parent) : QObject(parent)
{
    for (int i = 0; i < HistoryLength; ++i) {
        m_cpuHistory.append(0.0);
        m_memHistory.append(0.0);
    }
    const QByteArray stat = readFile(QStringLiteral("/proc/stat"));
    m_lastCpu = parseCpuTimes(stat);
    m_threads = countThreads(stat);
    m_disk = readDisk(m_diskPath);
    connect(&m_timer, &QTimer::timeout, this, &Metrics::sample);
    m_timer.start(1000);
}

void Metrics::setInterval(int ms)
{
    if (m_timer.interval() != ms)
        m_timer.start(ms);
}

void Metrics::setDiskPath(const QString &path)
{
    if (path == m_diskPath)
        return;
    m_diskPath = path;
    m_disk = readDisk(path);
    emit changed();
}

void Metrics::sample()
{
    const QByteArray stat = readFile(QStringLiteral("/proc/stat"));
    const CpuTimes now = parseCpuTimes(stat);
    m_cpuPercent = cpuPercentBetween(m_lastCpu, now);
    m_lastCpu = now;
    m_threads = countThreads(stat);
    m_ghz = readGhz();
    m_mem = parseMemory(readFile(QStringLiteral("/proc/meminfo")));
    // Disk use moves slowly; asking every few samples is plenty.
    if (m_diskTick++ % 5 == 0)
        m_disk = readDisk(m_diskPath);
    push(m_cpuHistory, m_cpuPercent);
    push(m_memHistory, memPercent());
    emit changed();
}

void Metrics::push(QVariantList &history, double value)
{
    history.append(value);
    while (history.size() > HistoryLength)
        history.removeFirst();
}

double Metrics::readGhz() const
{
    // The average current frequency of every thread, from cpufreq.
    const QDir dir(QStringLiteral("/sys/devices/system/cpu"));
    double sum = 0;
    int count = 0;
    for (const QString &cpu : dir.entryList({QStringLiteral("cpu[0-9]*")}, QDir::Dirs)) {
        const QByteArray khz = readFile(dir.filePath(cpu + QStringLiteral("/cpufreq/scaling_cur_freq"))).trimmed();
        bool ok = false;
        const double value = khz.toDouble(&ok);
        if (ok && value > 0) {
            sum += value;
            ++count;
        }
    }
    return count ? sum / count / 1e6 : 0;
}

int Metrics::cpuBusyThreads() const { return int(m_cpuPercent * m_threads / 100.0 + 0.5); }
double Metrics::memTotalGiB() const { return m_mem.totalKiB / KiBPerGiB; }
double Metrics::memUsedGiB() const { return (m_mem.totalKiB - m_mem.availableKiB) / KiBPerGiB; }
double Metrics::memPercent() const
{
    return m_mem.totalKiB ? 100.0 * double(m_mem.totalKiB - m_mem.availableKiB) / double(m_mem.totalKiB) : 0;
}
double Metrics::diskTotalGiB() const { return m_disk.totalBytes / BytesPerGiB; }
double Metrics::diskUsedGiB() const { return m_disk.usedBytes / BytesPerGiB; }
double Metrics::diskFreeGiB() const { return m_disk.freeBytes / BytesPerGiB; }
double Metrics::diskPercent() const
{
    const quint64 usable = m_disk.usedBytes + m_disk.freeBytes;
    return usable ? 100.0 * double(m_disk.usedBytes) / double(usable) : 0;
}
