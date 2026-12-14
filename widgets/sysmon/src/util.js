.pragma library

// Shared helpers for the four widget styles.

// Accent while comfortable, the theme's yellow from 70 % and red from 90 %.
function level(theme, percent) {
    if (percent >= 90) return theme.critical
    if (percent >= 70) return theme.warning
    return theme.accent
}

// LED cell colors by position, so the scale shows where the risk starts.
function zone(theme, index, cells) {
    const p = (index + 1) / cells * 100
    if (p > 90) return theme.critical
    if (p > 70) return theme.warning
    return theme.accent
}

function pct(value) { return Math.round(value) + "%" }
function gib(value) { return value >= 100 ? Math.round(value).toString() : value.toFixed(1) }

function withAlpha(color, alpha) { return Qt.rgba(color.r, color.g, color.b, alpha) }

// The three rows every style shows, in the same order and wording.
function rows(metrics) {
    return [
        { key: "cpu", label: "CPU", percent: metrics.cpuPercent,
          used: metrics.cpuBusyThreads + " / " + metrics.cpuThreads + " threads",
          free: metrics.cpuGhz > 0 ? metrics.cpuGhz.toFixed(1) + " GHz" : "",
          short: (metrics.cpuGhz > 0 ? metrics.cpuGhz.toFixed(1) + " GHz · " : "") + metrics.cpuThreads + " threads" },
        { key: "mem", label: "RAM", percent: metrics.memPercent,
          used: gib(metrics.memUsedGiB) + " / " + gib(metrics.memTotalGiB) + " GiB",
          free: gib(metrics.memTotalGiB - metrics.memUsedGiB) + " GiB free",
          short: gib(metrics.memUsedGiB) + "/" + gib(metrics.memTotalGiB) + " GiB · " + gib(metrics.memTotalGiB - metrics.memUsedGiB) + " free" },
        { key: "disk", label: "DSK", percent: metrics.diskPercent,
          used: metrics.diskError !== "" ? metrics.diskError : gib(metrics.diskUsedGiB) + " / " + gib(metrics.diskTotalGiB) + " GiB",
          free: metrics.diskError !== "" ? "" : gib(metrics.diskFreeGiB) + " GiB free",
          short: gib(metrics.diskUsedGiB) + "/" + gib(metrics.diskTotalGiB) + " G · " + gib(metrics.diskFreeGiB) + " free" },
    ]
}
