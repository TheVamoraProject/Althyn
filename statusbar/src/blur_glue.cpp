// Finds the native handles of a QML window for the blur API (common/src/blur.rs).
//
// Wayland: wl_display* (public Qt API) and the window's wl_surface* (needs Qt's
// private QPA header, `qt6-base-private-dev` on Debian-like systems; without it
// the blur API reports "unsupported" and the shell keeps its own look).
// X11: the window id.
#include <QGuiApplication>
#include <QWindow>
#include <QString>

#if __has_include(<QtGui/qpa/qplatformnativeinterface.h>)
#include <QtGui/qpa/qplatformnativeinterface.h>
#define ALTHYN_HAVE_QPA 1
#endif

// Returns 0 = not found / unsupported, 1 = Wayland, 2 = X11.
extern "C" int althyn_native_window(const char *name, void **display, void **surface, unsigned *xid)
{
    *display = nullptr;
    *surface = nullptr;
    *xid = 0;
    if (!qGuiApp)
        return 0;
    QWindow *window = nullptr;
    for (QWindow *w : QGuiApplication::allWindows()) {
        if (w->objectName() == QString::fromUtf8(name)) {
            window = w;
            break;
        }
    }
    if (!window)
        return 0;
    const QString platform = QGuiApplication::platformName();
    if (platform.startsWith(QLatin1String("wayland"))) {
#if defined(ALTHYN_HAVE_QPA)
        if (auto *ni = QGuiApplication::platformNativeInterface()) {
            *display = ni->nativeResourceForIntegration("wl_display");
            *surface = ni->nativeResourceForWindow("surface", window);
            return (*display && *surface) ? 1 : 0;
        }
#endif
        return 0;
    }
    if (platform == QLatin1String("xcb")) {
        *xid = static_cast<unsigned>(window->winId());
        return 2;
    }
    return 0;
}
