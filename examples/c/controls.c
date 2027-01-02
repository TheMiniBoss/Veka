/*
 * The controls, in C: a switch, a slider, a stepper, two pickers (segmented and as a menu) and a rule, which
 * set a shape live. As crates/veka/examples/controls.rs.
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <stdio.h>

#include "veka.h"

typedef struct {
    VekaState *visible;
    VekaState *size;
    VekaState *count;
    VekaState *shape;
    VekaState *color;
} Settings;

static const char *const SHAPES[] = {"Circle", "Square", "Capsule"};
static const char *const COLORS[] = {"Blue", "Green", "Orange"};
static const char *const TINTS[] = {"Blue", "Green", "Orange"};

/* The states of the view, always declared in the same order. */
static void setup(VekaContext *cx, void *user) {
    Settings *r = user;
    r->visible = veka_state_new_bool(cx, true);
    r->size = veka_state_new_number(cx, 60);
    r->count = veka_state_new_int(cx, 3);
    r->shape = veka_state_new_int(cx, 0);
    r->color = veka_state_new_int(cx, 0);
}

static VekaElement *body(VekaContext *cx, void *user) {
    Settings *r = user;
    float t = (float)veka_state_get_number(cx, r->size);
    int64_t count = veka_state_get_int(cx, r->count);
    int64_t shape = veka_state_get_int(cx, r->shape);
    int64_t color = veka_state_get_int(cx, r->color);
    const char *tint = TINTS[color >= 0 && color < 3 ? color : 0];

    VekaElement *shapes[5];
    size_t n = 0;
    if (veka_state_get_bool(cx, r->visible)) {
        for (int64_t i = 0; i < count && i < 5; i++) {
            VekaPaint *p = veka_token(tint, VEKA_HIERARCHY_PRIMARY);
            if (shape == 1) {
                shapes[n++] = veka_frame(veka_fill_paint(veka_rounded_rect(8), p), t, t);
            } else if (shape == 2) {
                shapes[n++] = veka_frame(veka_fill_paint(veka_capsule(), p), t * 1.4f, t);
            } else {
                shapes[n++] = veka_frame(veka_fill_paint(veka_circle(), p), t, t);
            }
        }
    }
    char title[32];
    snprintf(title, sizeof title, "Count: %lld", (long long)count);
    VekaElement *size[] = {veka_text("Size"), veka_slider(r->size, 20, 80, 5)};
    VekaElement *view[] = {
        veka_font(veka_text("Controls"), VEKA_FONT_TITLE),
        veka_toggle("Show the shapes", r->visible),
        veka_hstack(12, size, 2),
        veka_stepper(title, r->count, 1, 4, 1),
        veka_picker("Shape", r->shape, SHAPES, 3, VEKA_PICKER_STYLE_SEGMENTED),
        veka_picker("Color", r->color, COLORS, 3, VEKA_PICKER_STYLE_MENU),
        veka_divider(),
        veka_frame(veka_hstack(8, shapes, n), -1, 110),
        veka_spacer(),
    };
    return veka_padding(veka_vstack(12, view, sizeof view / sizeof view[0]), 24);
}

int main(void) {
    Settings r = {0};
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Controls", 520, 520, setup, body, &r);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
