// The parts of FBInk that Kuiwi needs. FBInk itself is built with `ioctl` renamed to `kuiwi_ioctl`, so that what it tells the
// screen can be kept for later, for Unkindle to show a picture with.
#include "fbink.h"

#include <linux/ioctl.h>
#include <stdarg.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

#ifdef __GLIBC__
typedef unsigned long request_t;
#else
typedef int request_t;
#endif

enum { SEND_UPDATE = 0x2E, LARGEST = 256 };

static bool only_keep;
static uint32_t kept_request, kept_size;
static unsigned char kept[LARGEST];

int kuiwi_ioctl(int fd, request_t request, ...) {
    va_list rest;
    va_start(rest, request);
    void *data = va_arg(rest, void *);
    va_end(rest);
    if (_IOC_TYPE(request) == 'F' && _IOC_NR(request) == SEND_UPDATE && _IOC_SIZE(request) <= LARGEST) {
        kept_request = (uint32_t) request;
        kept_size = _IOC_SIZE(request);
        memcpy(kept, data, kept_size);
        if (only_keep) {
            return 0;
        }
    }
    return ioctl(fd, request, data);
}

// `About` in screen.rs is the same.
struct about {
    char name[32];
    // Which way it was turned before, in quarters.
    uint8_t turned;
    // How the touchscreen lies on the screen. The axes are swapped first.
    bool swapped, mirrored_x, mirrored_y;
    uint16_t dpi;
    bool align_refresh;
    bool sunxi;
    uint32_t width, height, stride;
};

static bool cannot_wait;
static bool legacy_kobo;
static bool full_page_mode;
static bool color_ui;
static struct timespec last_refresh;

// Returns 0, or a negative number if FBInk does not know this screen.
int kuiwi_screen_init(int fd, struct about *about) {
    FBInkConfig config = { .is_quiet = true };
    int failed = fbink_init(fd, &config);
    if (failed) {
        return failed;
    }
    FBInkState state = { 0 };
    fbink_get_state(&config, &state);
    memcpy(about->name, state.device_name, sizeof(state.device_name));
    about->dpi = state.screen_dpi;
#ifdef FBINK_FOR_KOBO
    about->align_refresh = state.is_mtk;
    // HWTCON requires FULL with GLR16, except on the first generation.
    full_page_mode = state.is_mtk && state.device_id != DEVICE_KOBO_ELIPSA_2E;
    about->turned = fbink_rota_native_to_canonical(state.current_rota);
    about->swapped = state.touch_swap_axes;
    about->mirrored_x = state.touch_mirror_x;
    about->mirrored_y = state.touch_mirror_y;
    cannot_wait = state.unreliable_wait_for;
    if (state.is_sunxi) {
        // The display engine reads FBInk's ION layer, not the kernel's /dev/fb0 mapping.
        about->sunxi = true;
        failed = fbink_sunxi_ntx_enforce_rota(fd, FORCE_ROTA_UR, &config);
        if (failed < 0) {
            return failed;
        }
        fbink_get_state(&config, &state);
        about->width = state.screen_width;
        about->height = state.screen_height;
        about->stride = state.scanline_stride;
        return state.bpp == 8 && state.current_rota == FB_ROTATE_UR ? 0 : -1;
    }
    // Kobo's software turns the screen when it is held another way. Kuiwi turns its pictures itself. That software also changes
    // the 16 bits for each dot that a Kobo starts with to 32, and may not have run.
    // The older Mark 3 and 4 display controllers have limited framebuffer memory.
    legacy_kobo = !strcmp(state.device_platform, "Mark 3") || !strcmp(state.device_platform, "Mark 4");
    uint8_t depth = legacy_kobo ? 8U : 32U;
    failed = fbink_set_fb_info(fd, fbink_rota_canonical_to_native(FB_ROTATE_UR), depth, KEEP_CURRENT_GRAYSCALE, &config);
    // Above zero, it says what changed.
    return failed < 0 ? failed : 0;
#else
    color_ui = state.is_mtk && state.has_color_panel && state.bpp == 32U;
    return 0;
#endif
}

void kuiwi_screen_release(void) {
    // Rust owns the framebuffer descriptor. Only release FBInk's private resources.
    fbink_close(FBFD_AUTO);
}

// `how` is the number of a `How` in screen.rs.
int kuiwi_screen_refresh(int fd, uint32_t top, uint32_t left, uint32_t width, uint32_t height, int how) {
#ifdef FBINK_FOR_KOBO
#    define PAGE_FLASHES false
#else
// Page turns do not flash, but on Kindles the mode that removes traces only works when it is asked for like this.
#    define PAGE_FLASHES true
#endif
    static const struct { WFM_MODE_INDEX_T waveform; bool flashing; } WAYS[] = {
        { WFM_DU, false }, { WFM_GC16, false }, { WFM_REAGL, PAGE_FLASHES }, { WFM_GC16, true },
    };
    FBInkConfig config = { .is_quiet = true, .wfm_mode = WAYS[how].waveform, .is_flashing = WAYS[how].flashing };
    // As in KOReader, let pre-REAGL controllers select the partial waveform.
    if (legacy_kobo && !config.is_flashing && config.wfm_mode != WFM_DU) {
        config.wfm_mode = WFM_AUTO;
    } else if (full_page_mode && config.wfm_mode == WFM_REAGL) {
        config.is_flashing = true;
    } else if (color_ui && !config.is_flashing && config.wfm_mode == WFM_GC16) {
        config.wfm_mode = WFM_GL16;
    }
    clock_gettime(CLOCK_MONOTONIC, &last_refresh);
    return fbink_refresh(fd, top, left, width, height, &config);
}

void kuiwi_screen_wait(int fd) {
    // Some Kobos only answer after five seconds. A flash takes less than half of one.
    if (cannot_wait) {
        struct timespec now;
        clock_gettime(CLOCK_MONOTONIC, &now);
        long since = (now.tv_sec - last_refresh.tv_sec) * 1000 + (now.tv_nsec - last_refresh.tv_nsec) / 1000000;
        if (since >= 0 && since < 600) {
            usleep((useconds_t) (600 - since) * 1000);
        }
        return;
    }
    fbink_wait_for_complete(fd, LAST_MARKER);
}

// What would be sent to redraw this, without sending it. Returns its size, and puts the request's number in `request`.
uint32_t kuiwi_screen_plan(int fd, uint32_t width, uint32_t height, int how, uint32_t *request, unsigned char *data) {
    only_keep = true;
    kept_size = 0;
    kuiwi_screen_refresh(fd, 0, 0, width, height, how);
    only_keep = false;
    *request = kept_request;
    memcpy(data, kept, kept_size);
    return kept_size;
}
