/*
 * A window drawn entirely by Veka, in C: title bar, buttons, content.
 * The same view as crates/veka/examples/custom_window.rs.
 */
#include <stdio.h>

#include "veka.h"

typedef struct {
    VekaState *clicks;
} AppState;

static void increment(VekaContext *cx, void *user) {
    AppState *e = user;
    veka_state_set_int(cx, e->clicks, veka_state_get_int(cx, e->clicks) + 1);
}

static void setup(VekaContext *cx, void *user) {
    AppState *e = user;
    e->clicks = veka_state_new_int(cx, 0);
}

static VekaElement *body(VekaContext *cx, void *user) {
    AppState *e = user;
    char label[64];
    snprintf(label, sizeof label, "Clicks: %lld", (long long)veka_state_get_int(cx, e->clicks));

    VekaElement *shapes[] = {
        veka_frame(veka_fill(veka_rounded_rect(12), veka_hex(0x007AFF)), 80, 48),
        veka_frame(veka_fill(veka_capsule(), veka_hex(0xFF9500)), 96, 48),
        veka_frame(veka_fill(veka_circle(), veka_hex(0x34C759)), 48, 48),
    };
    VekaElement *content[] = {
        veka_font(veka_text("No system decoration"), VEKA_FONT_TITLE2),
        veka_text("Drag the bar to move, double-click to maximize."),
        veka_hstack(12, shapes, 3),
        veka_button(label, increment, e),
    };
    VekaElement *rows[] = {
        veka_title_bar("Veka — custom window"),
        veka_padding(veka_vstack(16, content, 4), 24),
        veka_spacer(),
    };
    return veka_vstack(0, rows, 3);
}

int main(void) {
    AppState e = {0};
    VekaWindowDesc desc = veka_window_desc_default("Veka");
    desc.width = 560;
    desc.height = 380;
    desc.min_width = 360;
    desc.min_height = 240;
    desc.chrome = VEKA_CHROME_CUSTOM;

    VekaApp *app = veka_app_new();
    veka_app_add_window_ex(app, &desc, setup, body, &e);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
