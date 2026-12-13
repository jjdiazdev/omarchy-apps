#include <QSignalSpy>
#include <QTest>

#include "agentcontroller.h"
#include "controller.h"
#include "server.h"

class FakePointer : public Pointer
{
public:
    void move(double dx, double dy) override { moves.append({dx, dy}); }
    void moveTo(double x, double y) override { jumps.append({x, y}); }
    void click(Button button) override { clicks.append(button); }
    void scroll(int steps) override { scrolls.append(steps); }
    void buttonDown(Button button) override { downs.append(button); }
    void buttonUp(Button button) override { ups.append(button); }

    QList<QPointF> moves;
    QList<QPointF> jumps;
    QList<Button> clicks;
    QList<int> scrolls;
    QList<Button> downs;
    QList<Button> ups;
};

class FakeNotifier : public Notifier
{
public:
    void notify(const char *message, Urgency) override { messages.append(QString::fromUtf8(message)); }

    QStringList messages;
};

class NumouseTests : public QObject
{
    Q_OBJECT

private slots:
    void togglesWithTheExactNotifications()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);

        controller.toggle();
        QVERIFY(controller.isActive());
        controller.toggle();
        QVERIFY(!controller.isActive());
        QCOMPARE(notifier.messages, QStringList({"Numpad Mouse Actived", "Numpad Mouse Deactivated"}));

        // Repeating a state does not notify again.
        controller.disable();
        QCOMPARE(notifier.messages.size(), 2);
    }

    void ignoresKeysWhileInactive()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);

        controller.press(6);
        controller.press(5);
        QTest::qWait(Controller::DoubleClickMs + 50);
        QVERIFY(pointer.moves.isEmpty());
        QVERIFY(pointer.clicks.isEmpty());
    }

    void keysPointTheRightWay_data()
    {
        QTest::addColumn<int>("key");
        QTest::addColumn<int>("sx");
        QTest::addColumn<int>("sy");
        QTest::newRow("1") << 1 << -1 << 1;
        QTest::newRow("2") << 2 << 0 << 1;
        QTest::newRow("3") << 3 << 1 << 1;
        QTest::newRow("4") << 4 << -1 << 0;
        QTest::newRow("6") << 6 << 1 << 0;
        QTest::newRow("7") << 7 << -1 << -1;
        QTest::newRow("8") << 8 << 0 << -1;
        QTest::newRow("9") << 9 << 1 << -1;
    }

    void keysPointTheRightWay()
    {
        QFETCH(int, key);
        QFETCH(int, sx);
        QFETCH(int, sy);
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(key);
        QCOMPARE(pointer.moves.size(), 1); // A tap moves at once.
        const QPointF first = pointer.moves.first();
        auto sign = [](double v) { return v > 1e-9 ? 1 : v < -1e-9 ? -1 : 0; };
        QCOMPARE(sign(first.x()), sx);
        QCOMPARE(sign(first.y()), sy);
        controller.release(key);
    }

    void heldKeysCombineAndStop()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(8);
        controller.press(6);
        QVERIFY(controller.direction().x() > 0.7 && controller.direction().y() < -0.7);

        // Opposite keys cancel out.
        controller.press(4);
        QVERIFY(qAbs(controller.direction().x()) < 1e-9);

        controller.release(8);
        controller.release(6);
        controller.release(4);
        const int count = pointer.moves.size();
        QTest::qWait(Controller::TickMs * 5);
        QCOMPARE(pointer.moves.size(), count);
    }

    void movesKeepGoingWhileHeld()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(6);
        QTest::qWait(100);
        QVERIFY(pointer.moves.size() > 3);
        controller.release(6);
    }

    void accelerates()
    {
        QCOMPARE(Controller::speedAt(0), Controller::MinSpeed);
        QVERIFY(Controller::speedAt(Controller::RampMs / 2) > Controller::MinSpeed);
        QCOMPARE(Controller::speedAt(Controller::RampMs), Controller::MaxSpeed);
        QCOMPARE(Controller::speedAt(Controller::RampMs * 10), Controller::MaxSpeed);
    }

    void disableStopsDrift()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(2);
        controller.disable();
        const int count = pointer.moves.size();
        QTest::qWait(Controller::TickMs * 5);
        QCOMPARE(pointer.moves.size(), count);
        QVERIFY(controller.direction().isNull());
    }

    void singleFiveIsLeftClick()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(5);
        controller.release(5);
        QVERIFY(pointer.clicks.isEmpty()); // Waits to rule out a double press.
        QTRY_COMPARE_WITH_TIMEOUT(pointer.clicks.size(), 1, Controller::DoubleClickMs * 3);
        QCOMPARE(pointer.clicks.first(), Pointer::Left);
    }

    void doubleFiveIsRightClick()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(5);
        controller.release(5);
        QTest::qWait(Controller::DoubleClickMs / 3);
        controller.press(5);
        controller.release(5);
        QCOMPARE(pointer.clicks, QList<Pointer::Button>({Pointer::Right}));
        QTest::qWait(Controller::DoubleClickMs + 50);
        QCOMPARE(pointer.clicks.size(), 1); // No stray left click afterwards.
    }

    void holdFiveThenMoveDrags()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(5);
        QVERIFY(pointer.downs.isEmpty()); // Nothing yet: could still be a click.
        controller.press(6);
        QCOMPARE(pointer.downs, QList<Pointer::Button>({Pointer::Left}));
        QVERIFY(!pointer.moves.isEmpty());
        QVERIFY(pointer.ups.isEmpty());

        // Changing direction keeps the button down.
        controller.release(6);
        controller.press(2);
        controller.release(2);
        QVERIFY(pointer.ups.isEmpty());

        controller.release(5);
        QCOMPARE(pointer.ups, QList<Pointer::Button>({Pointer::Left}));
        QTest::qWait(Controller::DoubleClickMs + 50);
        QVERIFY(pointer.clicks.isEmpty()); // No click undoes the selection.
        QCOMPARE(pointer.downs.size(), 1);
    }

    void moveThenFiveDrags()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(6);
        controller.press(5);
        QCOMPARE(pointer.downs, QList<Pointer::Button>({Pointer::Left}));
        controller.release(5);
        QCOMPARE(pointer.ups, QList<Pointer::Button>({Pointer::Left}));
        controller.release(6);
        QTest::qWait(Controller::DoubleClickMs + 50);
        QVERIFY(pointer.clicks.isEmpty());
    }

    void disableEndsDrag()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(5);
        controller.press(2);
        controller.disable();
        QCOMPARE(pointer.ups, QList<Pointer::Button>({Pointer::Left}));
        const int count = pointer.moves.size();
        QTest::qWait(Controller::TickMs * 5);
        QCOMPARE(pointer.moves.size(), count);

        // The next session starts clean: a lone 5 clicks again.
        controller.enable();
        controller.press(5);
        controller.release(5);
        QTRY_COMPARE_WITH_TIMEOUT(pointer.clicks.size(), 1, Controller::DoubleClickMs * 3);
        QCOMPARE(pointer.downs.size(), 1);
    }

    void plusScrollsUpEnterScrollsDown()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(Controller::ScrollUpKey);
        controller.release(Controller::ScrollUpKey);
        controller.press(Controller::ScrollDownKey);
        controller.release(Controller::ScrollDownKey);
        QCOMPARE(pointer.scrolls, QList<int>({-1, 1}));
        QTest::qWait(Controller::ScrollDelayMs + 50);
        QCOMPARE(pointer.scrolls.size(), 2); // Taps do not repeat.
        QVERIFY(pointer.moves.isEmpty());
    }

    void heldScrollRepeatsUntilRelease()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(Controller::ScrollDownKey);
        QTest::qWait(Controller::ScrollDelayMs / 2);
        QCOMPARE(pointer.scrolls.size(), 1); // Still in the initial pause.
        QTRY_VERIFY_WITH_TIMEOUT(pointer.scrolls.size() >= 4, Controller::ScrollDelayMs + Controller::ScrollRepeatMs * 6);
        controller.release(Controller::ScrollDownKey);
        const int count = pointer.scrolls.size();
        QTest::qWait(Controller::ScrollRepeatMs * 3);
        QCOMPARE(pointer.scrolls.size(), count);
        for (int step : pointer.scrolls)
            QCOMPARE(step, 1);
    }

    void disableStopsScrolling()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        controller.enable();

        controller.press(Controller::ScrollUpKey);
        controller.disable();
        QTest::qWait(Controller::ScrollDelayMs + Controller::ScrollRepeatMs * 3);
        QCOMPARE(pointer.scrolls.size(), 1);
    }

    void serverParsesCommands()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);

        QCOMPARE(Server::handle(&controller, nullptr, "status"), QByteArray("inactive\n"));
        QCOMPARE(Server::handle(&controller, nullptr, "toggle"), QByteArray("active\n"));
        QCOMPARE(Server::handle(&controller, nullptr, "press 6"), QByteArray("active\n"));
        QCOMPARE(Server::handle(&controller, nullptr, "release 6"), QByteArray("active\n"));
        QCOMPARE(Server::handle(&controller, nullptr, "press add"), QByteArray("active\n"));
        QCOMPARE(Server::handle(&controller, nullptr, "release add"), QByteArray("active\n"));
        QCOMPARE(Server::handle(&controller, nullptr, "press enter"), QByteArray("active\n"));
        QCOMPARE(Server::handle(&controller, nullptr, "release enter"), QByteArray("active\n"));
        QCOMPARE(pointer.scrolls, QList<int>({-1, 1}));
        QVERIFY(Server::handle(&controller, nullptr, "press 0").startsWith("error"));
        QVERIFY(Server::handle(&controller, nullptr, "press x").startsWith("error"));
        QVERIFY(Server::handle(&controller, nullptr, "jump").startsWith("error"));
        QCOMPARE(Server::handle(&controller, nullptr, "disable"), QByteArray("inactive\n"));
    }

    // --- Agent mode ---------------------------------------------------------

    void agentRefusesWhileOff()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        AgentController agent(&pointer, &notifier);
        agent.setDelaysEnabled(false);

        QVERIFY(!agent.moveTo(10, 10).isEmpty());
        QVERIFY(!agent.click(Pointer::Left).isEmpty());
        QVERIFY(!agent.drag(0, 0, 5, 5).isEmpty());
        QVERIFY(!agent.scroll(2).isEmpty());
        QVERIFY(pointer.jumps.isEmpty());
        QVERIFY(pointer.clicks.isEmpty());
        QVERIFY(pointer.downs.isEmpty());
        QVERIFY(pointer.scrolls.isEmpty());
    }

    void agentEnableNotifiesOnce()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        AgentController agent(&pointer, &notifier);

        agent.enable();
        agent.enable();
        QVERIFY(agent.isEnabled());
        agent.disable();
        agent.disable();
        QVERIFY(!agent.isEnabled());
        QCOMPARE(notifier.messages.size(), 2);
    }

    void agentActionsReachThePointer()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        AgentController agent(&pointer, &notifier);
        agent.setDelaysEnabled(false);
        agent.enable();

        QVERIFY(agent.moveTo(960, 540).isEmpty());
        QCOMPARE(pointer.jumps, QList<QPointF>({{960, 540}}));

        QVERIFY(agent.moveBy(-5, 7).isEmpty());
        QCOMPARE(pointer.moves, QList<QPointF>({{-5, 7}}));

        QVERIFY(agent.clickAt(Pointer::Middle, 100, 200).isEmpty());
        QCOMPARE(pointer.jumps.last(), QPointF(100, 200));
        QCOMPARE(pointer.clicks, QList<Pointer::Button>({Pointer::Middle}));

        QVERIFY(agent.doubleClickAt(30, 40).isEmpty());
        QCOMPARE(pointer.jumps.last(), QPointF(30, 40));
        QCOMPARE(pointer.clicks.mid(1), QList<Pointer::Button>({Pointer::Left, Pointer::Left}));

        QVERIFY(agent.scroll(-3).isEmpty());
        QCOMPARE(pointer.scrolls, QList<int>({-1, -1, -1}));
        QVERIFY(!agent.scroll(0).isEmpty());
    }

    void agentDragPressesMovesAndReleases()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        AgentController agent(&pointer, &notifier);
        agent.setDelaysEnabled(false);
        agent.enable();

        QVERIFY(agent.drag(10, 20, 110, 220).isEmpty());
        QCOMPARE(pointer.downs, QList<Pointer::Button>({Pointer::Left}));
        QCOMPARE(pointer.ups, QList<Pointer::Button>({Pointer::Left}));
        QCOMPARE(pointer.jumps.first(), QPointF(10, 20));
        QCOMPARE(pointer.jumps.last(), QPointF(110, 220));
        QCOMPARE(pointer.jumps.size(), AgentController::DragSteps + 1);
    }

    void agentDisableReleasesHeldButtons()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        AgentController agent(&pointer, &notifier);
        agent.setDelaysEnabled(false);
        agent.enable();

        QVERIFY(agent.buttonDown(Pointer::Left).isEmpty());
        QVERIFY(agent.buttonDown(Pointer::Left).isEmpty()); // Not pressed twice.
        QCOMPARE(pointer.downs.size(), 1);
        agent.disable();
        QCOMPARE(pointer.ups, QList<Pointer::Button>({Pointer::Left}));
    }

    void agentTurnsOffWhenIdle()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        AgentController agent(&pointer, &notifier);
        agent.setDelaysEnabled(false);
        agent.setIdleTimeout(80);
        agent.enable();

        QTest::qWait(50);
        QVERIFY(agent.moveTo(1, 1).isEmpty()); // A command restarts the timer.
        QTest::qWait(50);
        QVERIFY(agent.isEnabled());
        QTRY_VERIFY_WITH_TIMEOUT(!agent.isEnabled(), 500);
    }

    void agentIsIndependentOfKeypadMode()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        AgentController agent(&pointer, &notifier);
        agent.setDelaysEnabled(false);

        agent.enable();
        QVERIFY(!controller.isActive());
        QVERIFY(agent.click(Pointer::Left).isEmpty()); // Works with the keypad mode off.
        controller.press(6);
        QVERIFY(pointer.moves.isEmpty()); // The keypad stays off.
    }

    void serverParsesAgentCommands()
    {
        FakePointer pointer;
        FakeNotifier notifier;
        Controller controller(&pointer, &notifier);
        AgentController agent(&pointer, &notifier);
        agent.setDelaysEnabled(false);
        agent.setCursorQuery([] { return QStringLiteral("12 34"); });
        auto run = [&](const char *line) { return Server::handle(&controller, &agent, line); };

        QCOMPARE(run("agent status"), QByteArray("agent off\n"));
        QVERIFY(run("click").startsWith("error: agent mode is off"));
        QCOMPARE(run("agent enable"), QByteArray("agent on\n"));

        QCOMPARE(run("move-to 960 540"), QByteArray("ok\n"));
        QCOMPARE(run("move-by -3 4.5"), QByteArray("ok\n"));
        QCOMPARE(run("click"), QByteArray("ok\n"));
        QCOMPARE(run("click right"), QByteArray("ok\n"));
        QCOMPARE(run("click 100 200"), QByteArray("ok\n"));
        QCOMPARE(run("click middle 5 6"), QByteArray("ok\n"));
        QCOMPARE(run("double-click"), QByteArray("ok\n"));
        QCOMPARE(run("double-click 7 8"), QByteArray("ok\n"));
        QCOMPARE(run("down"), QByteArray("ok\n"));
        QCOMPARE(run("up left"), QByteArray("ok\n"));
        QCOMPARE(run("drag 0 0 10 10"), QByteArray("ok\n"));
        QCOMPARE(run("drag 0 0 10 10 right"), QByteArray("ok\n"));
        QCOMPARE(run("scroll 2"), QByteArray("ok\n"));
        QCOMPARE(run("where"), QByteArray("12 34\n"));

        QCOMPARE(pointer.moves, QList<QPointF>({{-3, 4.5}}));
        QCOMPARE(pointer.clicks.mid(0, 4), QList<Pointer::Button>({Pointer::Left, Pointer::Right, Pointer::Left, Pointer::Middle}));
        QCOMPARE(pointer.ups.mid(1), QList<Pointer::Button>({Pointer::Left, Pointer::Right}));

        QVERIFY(run("move-to 1").startsWith("error: usage"));
        QVERIFY(run("move-to a b").startsWith("error: usage"));
        QVERIFY(run("click sideways").startsWith("error: usage"));
        QVERIFY(run("click right 5").startsWith("error: usage"));
        QVERIFY(run("drag 1 2 3").startsWith("error: usage"));
        QVERIFY(run("scroll x").startsWith("error: usage"));
        QVERIFY(run("agent dance").startsWith("error: usage"));

        QCOMPARE(run("agent disable"), QByteArray("agent off\n"));
        QVERIFY(Server::handle(&controller, nullptr, "click").startsWith("error: agent commands are not available"));
    }
};

QTEST_GUILESS_MAIN(NumouseTests)
#include "numouse_tests.moc"
