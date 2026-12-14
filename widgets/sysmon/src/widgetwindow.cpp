#include "widgetwindow.h"

#include <LayerShellQt/window.h>
#include <QGuiApplication>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QScreen>

#include "metrics.h"
#include "theme.h"

WidgetWindow::WidgetWindow(ConfigWatcher *config, Metrics *metrics, Theme *theme, QObject *parent)
    : QObject(parent), m_config(config), m_metrics(metrics), m_theme(theme), m_settings(config->settings())
{
    m_metrics->setInterval(m_settings.interval);
    m_metrics->setDiskPath(m_settings.disk);
    connect(m_config, &ConfigWatcher::changed, this, &WidgetWindow::apply);
    // A monitor that is plugged in later may be the one the user asked for.
    connect(qGuiApp, &QGuiApplication::screenAdded, this, [this] {
        if (m_settings.monitor != QLatin1String("auto") && m_view && m_view->screen() != targetScreen())
            createView();
    });
    createView();
}

WidgetWindow::~WidgetWindow()
{
    delete m_view;
}

QScreen *WidgetWindow::targetScreen() const
{
    if (m_settings.monitor == QLatin1String("auto"))
        return nullptr;
    for (QScreen *screen : QGuiApplication::screens())
        if (screen->name() == m_settings.monitor)
            return screen;
    return nullptr;
}

void WidgetWindow::createView()
{
    // The layer, output and input region are fixed when a layer surface is
    // created, so changing one of them builds a fresh surface.
    if (m_view) {
        m_view->hide();
        m_view->deleteLater();
    }
    m_view = new QQuickView;
    m_view->setColor(Qt::transparent);
    m_view->setFlag(Qt::FramelessWindowHint);
    m_view->setFlag(Qt::WindowTransparentForInput, locked());
    m_view->setResizeMode(QQuickView::SizeViewToRootObject);
    m_view->setTitle(QStringLiteral("sysmon"));

    m_layer = LayerShellQt::Window::get(m_view);
    m_layer->setScope(QStringLiteral("sysmon"));
    m_layer->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityNone);
    m_layer->setExclusiveZone(0);
    m_layer->setLayer(onTop() ? LayerShellQt::Window::LayerOverlay : LayerShellQt::Window::LayerBottom);
    // With no monitor named, Hyprland puts the widget on the focused one.
    if (QScreen *screen = targetScreen()) {
        m_layer->setWantsToBeOnActiveScreen(false);
        m_layer->setScreen(screen);
    } else {
        m_layer->setWantsToBeOnActiveScreen(true);
    }

    QQmlContext *context = m_view->rootContext();
    context->setContextProperty(QStringLiteral("widget"), this);
    context->setContextProperty(QStringLiteral("metrics"), m_metrics);
    context->setContextProperty(QStringLiteral("theme"), m_theme);
    m_view->setSource(QUrl(QStringLiteral("qrc:/Main.qml")));
    if (m_view->status() == QQuickView::Error) {
        QStringList messages;
        for (const QQmlError &e : m_view->errors())
            messages << e.toString();
        m_error = messages.join(QLatin1Char('\n'));
        return;
    }

    applyGeometry();
    if (m_settings.visible || m_settings.drag)
        m_view->show();
}

void WidgetWindow::applyGeometry()
{
    if (!m_layer)
        return;
    using W = LayerShellQt::Window;
    const QString &p = m_settings.position;
    W::Anchors anchors = p.startsWith(QLatin1String("bottom")) ? W::AnchorBottom : W::AnchorTop;
    QMargins margins;
    if (p.startsWith(QLatin1String("bottom")))
        margins.setBottom(m_settings.offsetY);
    else
        margins.setTop(m_settings.offsetY);
    if (p.endsWith(QLatin1String("-left"))) {
        anchors |= W::AnchorLeft;
        margins.setLeft(m_settings.offsetX);
    } else if (p.endsWith(QLatin1String("-right"))) {
        anchors |= W::AnchorRight;
        margins.setRight(m_settings.offsetX);
    }
    m_layer->setAnchors(anchors);
    m_layer->setMargins(margins);
}

void WidgetWindow::apply(const Settings &previous)
{
    const Settings next = m_config->settings();
    const bool wasOnTop = onTop(), wasLocked = locked();
    m_settings = next;
    m_metrics->setInterval(next.interval);
    m_metrics->setDiskPath(next.disk);
    if (!next.drag)
        m_dragging = false;

    if (onTop() != wasOnTop || locked() != wasLocked || next.monitor != previous.monitor) {
        createView();
    } else {
        applyGeometry();
        const bool show = next.visible || next.drag;
        if (m_view && show != m_view->isVisible())
            show ? m_view->show() : m_view->hide();
    }
    emit changed();
}

void WidgetWindow::dragBy(double dx, double dy)
{
    if (!m_view || locked())
        return;
    const QSize area = m_view->screen() ? m_view->screen()->size() : QSize(1920, 1080);
    const QSize size = m_view->size();
    if (!m_dragging) {
        m_dragging = true;
        // A centered widget has no horizontal offset to move, so pin it to
        // the left edge where it is now and move it from there.
        if (m_settings.position == QLatin1String("top") || m_settings.position == QLatin1String("bottom")) {
            m_settings.position += QStringLiteral("-left");
            m_settings.offsetX = qMax(0, (area.width() - size.width()) / 2);
        }
    }
    const bool left = m_settings.position.endsWith(QLatin1String("-left"));
    const bool top = m_settings.position.startsWith(QLatin1String("top"));
    m_settings.offsetX = qBound(0, m_settings.offsetX + int(left ? dx : -dx), qMax(0, area.width() - size.width()));
    m_settings.offsetY = qBound(0, m_settings.offsetY + int(top ? dy : -dy), qMax(0, area.height() - size.height()));
    applyGeometry();
}

void WidgetWindow::dragEnd()
{
    if (!m_dragging)
        return;
    m_dragging = false;
    m_config->store(m_settings);
}

void WidgetWindow::finishDrag()
{
    Settings next = m_settings;
    next.drag = false;
    next.lock = true;
    next.visible = true;
    m_dragging = false;
    m_config->store(next);
}

void WidgetWindow::toggleLayer()
{
    Settings next = m_config->settings();
    next.layer = overlay() ? QStringLiteral("desktop") : QStringLiteral("overlay");
    m_config->store(next);
}
