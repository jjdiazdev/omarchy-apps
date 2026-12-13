#include "agentcontroller.h"

#include <QProcess>
#include <QThread>

namespace {

// `hyprctl cursorpos` prints "X, Y" in global layout coordinates.
QString hyprlandCursor()
{
    QProcess hyprctl;
    hyprctl.start(QStringLiteral("hyprctl"), {QStringLiteral("cursorpos")});
    if (!hyprctl.waitForFinished(2000))
        return {};
    const QStringList parts = QString::fromUtf8(hyprctl.readAllStandardOutput()).trimmed().split(',');
    if (parts.size() != 2)
        return {};
    return parts[0].trimmed() + ' ' + parts[1].trimmed();
}

} // namespace

AgentController::AgentController(Pointer *pointer, Notifier *notifier, QObject *parent)
    : QObject(parent), m_pointer(pointer), m_notifier(notifier), m_cursorQuery(hyprlandCursor)
{
    m_idle.setSingleShot(true);
    m_idle.setInterval(IdleTimeoutMs);
    connect(&m_idle, &QTimer::timeout, this, &AgentController::disable);
}

void AgentController::enable()
{
    m_idle.start();
    if (m_enabled)
        return;
    m_enabled = true;
    m_notifier->notify("Agent cursor control ON (Super + Alt + A to stop)", Notifier::Critical);
}

void AgentController::disable()
{
    m_idle.stop();
    if (!m_enabled)
        return;
    releaseHeld();
    m_enabled = false;
    m_notifier->notify("Agent cursor control OFF");
}

QString AgentController::ready()
{
    if (!m_enabled)
        return QStringLiteral("agent mode is off; run `numouse agent enable` first");
    m_idle.start(); // Any command keeps the session alive.
    return {};
}

void AgentController::pause(int ms) const
{
    if (m_delays && ms > 0)
        QThread::msleep(ms);
}

void AgentController::releaseHeld()
{
    // A button left down would keep dragging after the agent lets go.
    for (int button : std::as_const(m_held))
        m_pointer->buttonUp(Pointer::Button(button));
    m_held.clear();
}

QString AgentController::moveTo(double x, double y)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    m_pointer->moveTo(x, y);
    return {};
}

QString AgentController::moveBy(double dx, double dy)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    m_pointer->move(dx, dy);
    return {};
}

QString AgentController::click(Pointer::Button button)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    m_pointer->click(button);
    return {};
}

QString AgentController::clickAt(Pointer::Button button, double x, double y)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    m_pointer->moveTo(x, y);
    pause(HoverDelayMs);
    m_pointer->click(button);
    return {};
}

QString AgentController::doubleClick()
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    m_pointer->click(Pointer::Left);
    pause(DoubleClickGapMs);
    m_pointer->click(Pointer::Left);
    return {};
}

QString AgentController::doubleClickAt(double x, double y)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    m_pointer->moveTo(x, y);
    pause(HoverDelayMs);
    return doubleClick();
}

QString AgentController::buttonDown(Pointer::Button button)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    if (!m_held.contains(button)) {
        m_pointer->buttonDown(button);
        m_held.insert(button);
    }
    return {};
}

QString AgentController::buttonUp(Pointer::Button button)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    m_pointer->buttonUp(button);
    m_held.remove(button);
    return {};
}

QString AgentController::drag(double x1, double y1, double x2, double y2, Pointer::Button button)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    m_pointer->moveTo(x1, y1);
    pause(HoverDelayMs);
    m_pointer->buttonDown(button);
    // Move in steps: many apps only start a drag after seeing motion with the
    // button held, and ignore a single jump.
    for (int i = 1; i <= DragSteps; ++i) {
        pause(DragStepMs);
        const double t = double(i) / DragSteps;
        m_pointer->moveTo(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t);
    }
    pause(HoverDelayMs);
    m_pointer->buttonUp(button);
    return {};
}

QString AgentController::scroll(int steps)
{
    if (QString e = ready(); !e.isEmpty())
        return e;
    if (steps == 0)
        return QStringLiteral("scroll needs a non-zero number of steps");
    const int direction = steps > 0 ? 1 : -1;
    for (int i = 0; i < qAbs(steps); ++i) {
        m_pointer->scroll(direction);
        pause(DragStepMs);
    }
    return {};
}

QString AgentController::where() const
{
    return m_cursorQuery ? m_cursorQuery() : QString();
}
