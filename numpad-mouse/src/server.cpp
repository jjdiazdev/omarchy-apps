#include "server.h"

#include <QDir>
#include <QLocalSocket>
#include <QStandardPaths>

#include "agentcontroller.h"
#include "controller.h"

Server::Server(Controller *controller, AgentController *agent, QObject *parent)
    : QObject(parent), m_controller(controller), m_agent(agent)
{
    connect(&m_server, &QLocalServer::newConnection, this, [this] {
        while (QLocalSocket *socket = m_server.nextPendingConnection()) {
            connect(socket, &QLocalSocket::disconnected, socket, &QObject::deleteLater);
            connect(socket, &QLocalSocket::readyRead, socket, [this, socket] {
                while (socket->canReadLine()) {
                    socket->write(handle(m_controller, m_agent, socket->readLine().trimmed()));
                    socket->flush();
                }
            });
        }
    });
}

QString Server::socketPath()
{
    QString dir = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (dir.isEmpty())
        dir = QDir::tempPath();
    return dir + QStringLiteral("/numouse.sock");
}

bool Server::listen(const QString &path)
{
    m_server.setSocketOptions(QLocalServer::UserAccessOption);
    if (m_server.listen(path))
        return true;
    // A crashed daemon leaves its socket behind. Only remove it once nothing
    // answers on it, so a second daemon never steals the first one's socket.
    QLocalSocket probe;
    probe.connectToServer(path);
    if (probe.waitForConnected(200))
        return false;
    QLocalServer::removeServer(path);
    return m_server.listen(path);
}

namespace {

bool parseButton(const QByteArray &name, Pointer::Button *button)
{
    if (name == "left") {
        *button = Pointer::Left;
    } else if (name == "right") {
        *button = Pointer::Right;
    } else if (name == "middle") {
        *button = Pointer::Middle;
    } else {
        return false;
    }
    return true;
}

// Reads `count` numbers starting at parts[from]; false if any is missing or bad.
bool parseNumbers(const QList<QByteArray> &parts, int from, int count, double *out)
{
    if (parts.size() < from + count)
        return false;
    for (int i = 0; i < count; ++i) {
        bool ok = false;
        out[i] = parts[from + i].toDouble(&ok);
        if (!ok)
            return false;
    }
    return true;
}

QByteArray reply(const QString &error)
{
    return error.isEmpty() ? QByteArray("ok\n") : "error: " + error.toUtf8() + '\n';
}

QByteArray usageError(const char *usage)
{
    return QByteArray("error: usage: ") + usage + '\n';
}

// The agent commands. Returns an empty array when `command` is not one of them.
QByteArray handleAgent(AgentController *agent, const QByteArray &command, const QList<QByteArray> &parts)
{
    static const QList<QByteArray> commands = {
        "agent", "move-to", "move-by", "click", "double-click", "down", "up", "drag", "scroll", "where",
    };
    if (!commands.contains(command))
        return {};
    if (!agent)
        return "error: agent commands are not available\n";

    const int argc = parts.size() - 1;
    double n[4];
    Pointer::Button button = Pointer::Left;

    if (command == "agent") {
        const QByteArray sub = parts.value(1);
        if (sub == "enable") {
            agent->enable();
        } else if (sub == "disable") {
            agent->disable();
        } else if (sub != "status") {
            return usageError("agent enable|disable|status");
        }
        return agent->isEnabled() ? "agent on\n" : "agent off\n";
    }
    if (command == "where") {
        const QString pos = agent->where();
        return pos.isEmpty() ? QByteArray("error: cannot read the cursor position\n") : pos.toUtf8() + '\n';
    }
    if (command == "move-to" || command == "move-by") {
        if (argc != 2 || !parseNumbers(parts, 1, 2, n))
            return usageError(command == "move-to" ? "move-to X Y" : "move-by DX DY");
        return reply(command == "move-to" ? agent->moveTo(n[0], n[1]) : agent->moveBy(n[0], n[1]));
    }
    if (command == "click") {
        // click | click BUTTON | click X Y | click BUTTON X Y
        int at = 1;
        if (argc == 1 || argc == 3) {
            if (!parseButton(parts[1], &button))
                return usageError("click [left|right|middle] [X Y]");
            at = 2;
        }
        if (argc == 0 || argc == 1)
            return reply(agent->click(button));
        if ((argc == 2 || argc == 3) && parseNumbers(parts, at, 2, n))
            return reply(agent->clickAt(button, n[0], n[1]));
        return usageError("click [left|right|middle] [X Y]");
    }
    if (command == "double-click") {
        if (argc == 0)
            return reply(agent->doubleClick());
        if (argc == 2 && parseNumbers(parts, 1, 2, n))
            return reply(agent->doubleClickAt(n[0], n[1]));
        return usageError("double-click [X Y]");
    }
    if (command == "down" || command == "up") {
        if (argc > 1 || (argc == 1 && !parseButton(parts[1], &button)))
            return usageError(command == "down" ? "down [left|right|middle]" : "up [left|right|middle]");
        return reply(command == "down" ? agent->buttonDown(button) : agent->buttonUp(button));
    }
    if (command == "drag") {
        if ((argc != 4 && argc != 5) || !parseNumbers(parts, 1, 4, n)
            || (argc == 5 && !parseButton(parts[5], &button)))
            return usageError("drag X1 Y1 X2 Y2 [left|right|middle]");
        return reply(agent->drag(n[0], n[1], n[2], n[3], button));
    }
    // scroll
    bool ok = false;
    const int steps = parts.value(1).toInt(&ok);
    if (argc != 1 || !ok)
        return usageError("scroll N (positive scrolls down)");
    return reply(agent->scroll(steps));
}

} // namespace

QByteArray Server::handle(Controller *controller, AgentController *agent, const QByteArray &line)
{
    const QList<QByteArray> parts = line.simplified().split(' ');
    const QByteArray command = parts.value(0);

    if (const QByteArray agentReply = handleAgent(agent, command, parts); !agentReply.isEmpty())
        return agentReply;

    if (command == "enable") {
        controller->enable();
    } else if (command == "disable") {
        controller->disable();
    } else if (command == "toggle") {
        controller->toggle();
    } else if (command == "press" || command == "release") {
        const QByteArray name = parts.value(1);
        bool ok = false;
        int key = name.toInt(&ok);
        if (name == "add") {
            key = Controller::ScrollUpKey;
        } else if (name == "enter") {
            key = Controller::ScrollDownKey;
        } else if (!ok || key < 1 || key > 9) {
            return "error: expected a key from 1 to 9, add, or enter\n";
        }
        command == "press" ? controller->press(key) : controller->release(key);
    } else if (command == "status") {
        // Falls through to the reply below.
    } else {
        return "error: unknown command\n";
    }
    return controller->isActive() ? "active\n" : "inactive\n";
}
