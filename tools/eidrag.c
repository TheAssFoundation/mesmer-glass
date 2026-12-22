/* SPDX-License-Identifier: GPL-3.0-only
 * eidrag X1 Y1 X2 Y2 STEPS HOLD_SECONDS
 * Drag test helper for a nested cosmic-comp on a PRIVATE session bus. Derived from the owner's
 * cosmic-hdr packaging/arch-mesmerize/eipointer.c (GPL-3.0-only): same bus name and EI sender socket,
 * but it presses the left button at X1,Y1, moves in STEPS steps to X2,Y2, releases, then holds for
 * HOLD_SECONDS. Never point it at the real session bus.
 * Build: gcc -O2 -o eidrag eidrag.c $(pkg-config --cflags --libs libei-1.0 libsystemd)
 */
#include <libei.h>
#include <linux/input-event-codes.h>
#include <systemd/sd-bus.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static double now_s(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static void msleep(int ms) { usleep((useconds_t)ms * 1000); }

static void move_to(struct ei *ei, struct ei_device *d, double x, double y) {
    ei_device_pointer_motion_absolute(d, x, y);
    ei_device_frame(d, ei_now(ei));
}

int main(int argc, char **argv) {
    if (argc != 7) { fprintf(stderr, "usage: eidrag X1 Y1 X2 Y2 STEPS HOLD_SECONDS\n"); return 2; }
    double x1 = atof(argv[1]), y1 = atof(argv[2]), x2 = atof(argv[3]), y2 = atof(argv[4]);
    int steps = atoi(argv[5]); double hold = atof(argv[6]);
    if (steps < 1) steps = 1;
    if (!getenv("MZ_PRIVATE_BUS")) { fprintf(stderr, "refusing: set MZ_PRIVATE_BUS=1 on a private bus\n"); return 2; }
    sd_bus *bus = NULL; sd_bus_error err = SD_BUS_ERROR_NULL; sd_bus_message *reply = NULL;
    int r = sd_bus_open_user(&bus);
    if (r < 0) { fprintf(stderr, "bus: %s\n", strerror(-r)); return 1; }
    r = sd_bus_request_name(bus, "com.system76.CosmicOSK", 0);
    if (r < 0) { fprintf(stderr, "request_name: %s\n", strerror(-r)); return 1; }
    r = sd_bus_call_method(bus, "com.system76.CosmicComp", "/com/system76/CosmicComp/Ei",
                           "com.system76.CosmicComp.Ei", "GetSenderSocket", &err, &reply, "u", 2u);
    if (r < 0) { fprintf(stderr, "GetSenderSocket: %s\n", err.message ? err.message : strerror(-r)); return 1; }
    int fd; sd_bus_message_read(reply, "h", &fd); fd = dup(fd); sd_bus_message_unref(reply);
    struct ei *ei = ei_new_sender(NULL);
    ei_configure_name(ei, "mz-drag-test");
    if ((r = ei_setup_backend_fd(ei, fd)) < 0) { fprintf(stderr, "ei setup: %s\n", strerror(-r)); return 1; }
    struct ei_device *abs = NULL; int done = 0; uint32_t seq = 1;
    double deadline = now_s() + 10, end = 0;
    while (1) {
        double t = now_s();
        if (!done && !abs && t > deadline) { fprintf(stderr, "no absolute pointer device\n"); return 1; }
        if (done && t > end) break;
        struct pollfd p = { .fd = ei_get_fd(ei), .events = POLLIN };
        poll(&p, 1, 100);
        ei_dispatch(ei);
        struct ei_event *ev;
        while ((ev = ei_get_event(ei))) {
            switch (ei_event_get_type(ev)) {
            case EI_EVENT_SEAT_ADDED:
                ei_seat_bind_capabilities(ei_event_get_seat(ev), EI_DEVICE_CAP_POINTER_ABSOLUTE,
                                          EI_DEVICE_CAP_BUTTON, NULL);
                break;
            case EI_EVENT_DEVICE_RESUMED: {
                struct ei_device *d = ei_event_get_device(ev);
                if (!done && !abs && ei_device_has_capability(d, EI_DEVICE_CAP_POINTER_ABSOLUTE)) {
                    abs = ei_device_ref(d);
                    ei_device_start_emulating(abs, seq++);
                    /* the same +8 px nudge as eipointer, so the first motion is never at the edge */
                    move_to(ei, abs, x1 + 8, y1 + 8);
                    move_to(ei, abs, x1, y1);
                    msleep(400);
                    ei_device_button_button(abs, BTN_LEFT, true);
                    ei_device_frame(abs, ei_now(ei));
                    msleep(250);
                    for (int i = 1; i <= steps; i++) {
                        double f = (double)i / steps;
                        move_to(ei, abs, x1 + (x2 - x1) * f, y1 + (y2 - y1) * f);
                        msleep(30);
                    }
                    msleep(300);
                    ei_device_button_button(abs, BTN_LEFT, false);
                    ei_device_frame(abs, ei_now(ei));
                    msleep(200);
                    /* after the release, move back with no button held: a drag that is still stuck follows this */
                    double ax = getenv("MZ_AFTER_X") ? atof(getenv("MZ_AFTER_X")) : x2 - 300;
                    for (int i = 1; i <= steps; i++) {
                        double f = (double)i / steps;
                        move_to(ei, abs, x2 + (ax - x2) * f, y2);
                        msleep(30);
                    }
                    msleep(200);
                    ei_device_stop_emulating(abs);
                    printf("dragged %.0f,%.0f -> %.0f,%.0f in %d steps, released\n", x1, y1, x2, y2, steps);
                    fflush(stdout);
                    done = 1; end = now_s() + hold;
                }
                break;
            }
            case EI_EVENT_DISCONNECT:
                fprintf(stderr, "EI disconnected\n"); return 1;
            default: break;
            }
            ei_event_unref(ev);
        }
    }
    if (abs) ei_device_unref(abs);
    ei_unref(ei); sd_bus_unref(bus);
    return 0;
}
