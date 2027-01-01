/* Android hwcomposer2 through libhybris, for the `hwc` backend (Droidian).
 * The call order follows Droidian's wlroots backend/hwcomposer/hwcomposer2.c (MIT). */
#include <android-config.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

#include <EGL/egl.h>
#include <hybris/hwc2/hwc2_compatibility_layer.h>
#include <hybris/hwcomposerwindow/hwcomposer.h>

#define SAY(...) do { fprintf(stderr, "hwc: " __VA_ARGS__); fputc('\n', stderr); } while (0)

struct althyn_hwc {
    int width, height;
    float dpi;
    long long vsync_ns;
    void *egl_display, *egl_config;
    struct ANativeWindow *window;
};

static struct {
    HWC2EventListener listener;
    hwc2_compat_device_t *device;
    hwc2_compat_display_t *display;
    hwc2_compat_layer_t *layer;
    volatile int connected;
    volatile hwc2_display_t id;
    /* Buffer shown by the last present; its present fence frees it for reuse. */
    struct ANativeWindowBuffer *last_buffer;
} hwc = { .last_buffer = NULL };

static void on_vsync(HWC2EventListener *self, int32_t seq, hwc2_display_t display, int64_t ts) {
    (void)self; (void)seq; (void)display; (void)ts;
}

static void on_refresh(HWC2EventListener *self, int32_t seq, hwc2_display_t display) {
    (void)self; (void)seq; (void)display;
}

static void on_hotplug(HWC2EventListener *self, int32_t seq, hwc2_display_t display, bool connected, bool primary) {
    (void)self; (void)seq;
    SAY("hotplug display=%llu connected=%d primary=%d", (unsigned long long)display, connected, primary);
    hwc2_compat_device_on_hotplug(hwc.device, display, connected);
    if (connected && (primary || !hwc.connected)) {
        hwc.id = display;
        hwc.connected = 1;
    }
}

/* called by libhybris from inside eglSwapBuffers.
 *
 * A HWC2 present fence signals when frame n is on screen and the buffer used
 * by frame n-1 is no longer needed (it is not a per-buffer release fence).
 * So attach present's fence to the previously presented buffer instead of
 * waiting on it here, and let dequeueBuffer's acquire fence wait for it.
 * Waiting in present blocks the compositor and, with only the fence on the
 * wrong buffer, lets the GPU redraw a buffer while HWC is still scanning it
 * out (random black rectangles).
 */
static void present(void *data, struct ANativeWindow *window, struct ANativeWindowBuffer *buffer) {
    (void)data; (void)window;
    uint32_t types = 0, requests = 0;
    int acquire = HWCNativeBufferGetFence(buffer);
    hwc2_error_t err = hwc2_compat_display_validate(hwc.display, &types, &requests);
    if ((err != HWC2_ERROR_NONE && err != HWC2_ERROR_HAS_CHANGES) || types || requests) {
        SAY("validate failed: error=%d types=%u requests=%u", err, types, requests);
        /* HWC did not take the acquire fence, give it back to the buffer. */
        HWCNativeBufferSetFence(buffer, acquire);
        return;
    }
    if (err == HWC2_ERROR_HAS_CHANGES)
        hwc2_compat_display_accept_changes(hwc.display);
    if (hwc2_compat_display_set_client_target(hwc.display, 0, buffer, acquire, HAL_DATASPACE_UNKNOWN) != HWC2_ERROR_NONE) {
        SAY("set client target failed");
        /* set_client_target took ownership of the acquire fence even on failure. */
        HWCNativeBufferSetFence(buffer, -1);
        return;
    }

    int fence = -1;
    err = hwc2_compat_display_present(hwc.display, &fence);
    if (err != HWC2_ERROR_NONE) {
        SAY("present failed: %d", err);
        if (fence >= 0)
            close(fence);
        HWCNativeBufferSetFence(buffer, -1);
        return;
    }

    /* Release fence for the buffer we just presented (usually none for CLIENT). */
    int release = -1;
    hwc2_compat_out_fences_t *fences = NULL;
    if (hwc2_compat_display_get_release_fences(hwc.display, &fences) == HWC2_ERROR_NONE) {
        release = hwc2_compat_out_fences_get_fence(fences, hwc.layer);
        hwc2_compat_out_fences_destroy(fences);
    }
    HWCNativeBufferSetFence(buffer, release);

    if (hwc.last_buffer) {
        int old = HWCNativeBufferGetFence(hwc.last_buffer);
        if (old >= 0)
            close(old);
        HWCNativeBufferSetFence(hwc.last_buffer, fence);
    } else if (fence >= 0) {
        close(fence);
    }
    hwc.last_buffer = buffer;
}

int althyn_hwc_power(int on) {
    int err = hwc2_compat_display_set_power_mode(hwc.display, on ? HWC2_POWER_MODE_ON : HWC2_POWER_MODE_OFF);
    if (err != HWC2_ERROR_NONE)
        SAY("power %s failed: %d", on ? "on" : "off", err);
    return err == HWC2_ERROR_NONE;
}

int althyn_hwc_open(struct althyn_hwc *out) {
    setenv("EGL_PLATFORM", "hwcomposer", 1);

    SAY("connecting to the composer");
    hwc.device = hwc2_compat_device_new(false);
    if (!hwc.device) { SAY("no hwc2 device"); return 0; }
    hwc.listener.on_vsync_received = on_vsync;
    hwc.listener.on_hotplug_received = on_hotplug;
    hwc.listener.on_refresh_received = on_refresh;
    hwc2_compat_device_register_callback(hwc.device, &hwc.listener, 0);
    for (int i = 0; i < 500 && !hwc.connected; i++)
        usleep(10000);
    if (!hwc.connected) { SAY("no display reported after 5 s"); return 0; }

    hwc.display = hwc2_compat_device_get_display_by_id(hwc.device, hwc.id);
    if (!hwc.display) { SAY("cannot get the display"); return 0; }
    HWC2DisplayConfig *config = hwc2_compat_display_get_active_config(hwc.display);
    if (!config) { SAY("no active display config"); return 0; }
    out->width = config->width;
    out->height = config->height;
    out->dpi = config->dpiX;
    out->vsync_ns = config->vsyncPeriod;
    SAY("display %dx%d dpi=%.0f vsync=%lld ns", out->width, out->height, out->dpi, out->vsync_ns);
    althyn_hwc_power(1);

    hwc2_compat_layer_t *layer = hwc.layer = hwc2_compat_display_create_layer(hwc.display);
    if (!layer) { SAY("cannot create a layer"); return 0; }
    hwc2_compat_layer_set_blend_mode(layer, HWC2_BLEND_MODE_NONE);
    hwc2_compat_layer_set_composition_type(layer, HWC2_COMPOSITION_CLIENT);
    hwc2_compat_layer_set_source_crop(layer, 0.0f, 0.0f, out->width, out->height);
    hwc2_compat_layer_set_display_frame(layer, 0, 0, out->width, out->height);
    hwc2_compat_layer_set_visible_region(layer, 0, 0, out->width, out->height);

    out->window = HWCNativeWindowCreate(out->width, out->height, HAL_PIXEL_FORMAT_RGBA_8888, present, NULL);
    if (!out->window) { SAY("cannot create the native window"); return 0; }

    EGLDisplay egl = eglGetDisplay(EGL_DEFAULT_DISPLAY);
    if (egl == EGL_NO_DISPLAY || !eglInitialize(egl, NULL, NULL) || !eglBindAPI(EGL_OPENGL_ES_API)) {
        SAY("EGL init failed: 0x%x", eglGetError());
        return 0;
    }
    const EGLint attributes[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
        EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_NONE,
    };
    EGLConfig egl_config;
    EGLint count = 0;
    if (!eglChooseConfig(egl, attributes, &egl_config, 1, &count) || count < 1) {
        SAY("no EGL config");
        return 0;
    }
    out->egl_display = egl;
    out->egl_config = egl_config;
    return 1;
}
