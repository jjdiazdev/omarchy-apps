#pragma once

// The controllers only need to move, click, and drag, so they talk to this interface.
// The daemon backs it with a Wayland virtual pointer and the tests with a fake
// that records what it was asked to do.
class Pointer
{
public:
    enum Button { Left, Right, Middle };

    virtual ~Pointer() = default;
    virtual void move(double dx, double dy) = 0;
    // Jump to a point in global layout coordinates (logical pixels, the same
    // numbers `hyprctl cursorpos` prints).
    virtual void moveTo(double x, double y) = 0;
    virtual void click(Button button) = 0;
    // Hold a button down until buttonUp, for dragging and selecting text.
    virtual void buttonDown(Button button) = 0;
    virtual void buttonUp(Button button) = 0;
    // One wheel notch per step; positive steps scroll down, like a wheel.
    virtual void scroll(int steps) = 0;
};

// Notifications go through this interface for the same reason.
class Notifier
{
public:
    enum Urgency { Normal, Critical };

    virtual ~Notifier() = default;
    virtual void notify(const char *message, Urgency urgency = Normal) = 0;
};
