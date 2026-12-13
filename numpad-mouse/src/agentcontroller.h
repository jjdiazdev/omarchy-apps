#pragma once

#include <QObject>
#include <QPointF>
#include <QSet>
#include <QString>
#include <QTimer>
#include <functional>

#include "pointer.h"

// Precise pointer control for scripts and AI agents: jump to a point, click,
// double click, drag, scroll. It is separate from the keypad Controller and
// stays off until `numouse agent enable`; every action is refused while it is
// off. It turns itself off after a stretch without commands, and
// Super + Alt + A turns it off at once.
class AgentController : public QObject
{
    Q_OBJECT

public:
    static constexpr int IdleTimeoutMs = 10 * 60 * 1000;
    static constexpr int HoverDelayMs = 40;  // let the app see the hover before a button
    static constexpr int DoubleClickGapMs = 60;
    static constexpr int DragSteps = 12;
    static constexpr int DragStepMs = 15;

    AgentController(Pointer *pointer, Notifier *notifier, QObject *parent = nullptr);

    bool isEnabled() const { return m_enabled; }
    void enable();
    void disable();

    // Each action returns an empty string on success, otherwise the error.
    QString moveTo(double x, double y);
    QString moveBy(double dx, double dy);
    QString click(Pointer::Button button);
    QString clickAt(Pointer::Button button, double x, double y);
    QString doubleClick();
    QString doubleClickAt(double x, double y);
    QString buttonDown(Pointer::Button button);
    QString buttonUp(Pointer::Button button);
    QString drag(double x1, double y1, double x2, double y2, Pointer::Button button = Pointer::Left);
    QString scroll(int steps);

    // Where the pointer is, as "X Y"; empty when it cannot be read.
    QString where() const;

    // Seams for the tests: no real pauses, a short idle timeout, a fake cursor.
    void setDelaysEnabled(bool enabled) { m_delays = enabled; }
    void setIdleTimeout(int ms) { m_idle.setInterval(ms); }
    void setCursorQuery(std::function<QString()> query) { m_cursorQuery = std::move(query); }

private:
    QString ready();
    void pause(int ms) const;
    void releaseHeld();

    Pointer *m_pointer;
    Notifier *m_notifier;
    bool m_enabled = false;
    bool m_delays = true;
    QSet<int> m_held;
    QTimer m_idle;
    std::function<QString()> m_cursorQuery;
};
