// The parts of FBInk that Kuiwi needs. FBInk itself is built with `ioctl` renamed to `kuiwi_ioctl`, so that what it tells the
// screen can be kept for later, for Unkindle to show a picture with.
#include "fbink.h"

#include <linux/ioctl.h>
#include <stdarg.h>
#include <string.h>
#include <sys/ioctl.h>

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

// Returns 0, or a negative number if FBInk does not know this screen. `name` has room for 32 letters.
int kuiwi_screen_init(int fd, char *name) {
    FBInkConfig config = { .is_quiet = true };
    int failed = fbink_init(fd, &config);
    if (failed) {
        return failed;
    }
    FBInkState state = { 0 };
    fbink_get_state(&config, &state);
    memcpy(name, state.device_name, sizeof(state.device_name));
    return 0;
}

// `how` is the number of a `How` in screen.rs.
int kuiwi_screen_refresh(int fd, uint32_t top, uint32_t left, uint32_t width, uint32_t height, int how) {
    // Page turns do not flash, but on Kindles the mode that removes traces only works when it is asked for like this.
    static const struct { WFM_MODE_INDEX_T waveform; bool flashing; } WAYS[] = {
        { WFM_DU, false }, { WFM_GC16, false }, { WFM_REAGL, true }, { WFM_GC16, true },
    };
    FBInkConfig config = { .is_quiet = true, .wfm_mode = WAYS[how].waveform, .is_flashing = WAYS[how].flashing };
    return fbink_refresh(fd, top, left, width, height, &config);
}

void kuiwi_screen_wait(int fd) {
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
