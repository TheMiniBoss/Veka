/*
 * The example of step 1, in C: a window with text, shapes, stacks and a button that counts the clicks. The
 * same view as crates/veka/examples/counter.rs.
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <stdio.h>

#include "veka.h"

typedef struct {
    VekaState *clicks;
} Counter;

static void increment(VekaContext *cx, void *user) {
    Counter *c = user;
    veka_state_set_int(cx, c->clicks, veka_state_get_int(cx, c->clicks) + 1);
}

/* The states of the view, always declared in the same order. */
static void setup(VekaContext *cx, void *user) {
    Counter *c = user;
    c->clicks = veka_state_new_int(cx, 0);
}

/* The view: Veka calls it again when a state changes. */
static VekaElement *body(VekaContext *cx, void *user) {
    Counter *c = user;
    char label[64];
    snprintf(label, sizeof label, "Clicks: %lld", (long long)veka_state_get_int(cx, c->clicks));

    VekaElement *shapes[] = {
        veka_frame(veka_fill(veka_rounded_rect(12), veka_hex(0x007AFF)), 80, 48),
        veka_frame(veka_fill(veka_capsule(), veka_hex(0xFF9500)), 96, 48),
        veka_frame(veka_fill(veka_circle(), veka_hex(0x34C759)), 48, 48),
    };
    VekaElement *rows[] = {
        veka_font(veka_text("Hello Veka"), VEKA_FONT_TITLE),
        veka_hstack(12, shapes, 3),
        veka_button(label, increment, c),
    };
    return veka_padding(veka_vstack(16, rows, 3), 24);
}

int main(void) {
    Counter c = {0};
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Counter", 480, 320, setup, body, &c);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
