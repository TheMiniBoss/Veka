/*
 * Blend modes in C: the same pattern in each box, mixed with the gradient of the box by a different mode; at
 * the bottom, an opacity without and with a group. The same idea as crates/veka/examples/blend_modes.rs.
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <stdio.h>

#include "veka.h"

static const char *const NAMES[21] = {
    "normal",     "multiply",   "screen",     "overlay",    "darken",     "lighten",    "colorDodge",
    "colorBurn",  "softLight",  "hardLight",  "difference", "exclusion",  "hue",        "saturation",
    "color",      "luminosity", "sourceAtop", "destinationOver", "destinationOut", "plusDarker", "plusLighter",
};

typedef struct {
    VekaState *turn; /* angle of the pattern, in degrees */
} BlendModes;

static void setup(VekaContext *cx, void *user) {
    BlendModes *f = user;
    f->turn = veka_state_new_number(cx, 0.0);
}

static void add(VekaContext *cx, void *user) {
    BlendModes *f = user;
    veka_state_set_number(cx, f->turn, veka_state_get_number(cx, f->turn) + 90.0);
}

static void spin(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_smooth(), add, user);
}

/* The colors come from the theme's tokens (light or dark variant, as in Rust). */
static VekaElement *circle(const char *token, float x, float y) {
    return veka_offset(veka_frame(veka_fill_paint(veka_circle(), veka_token(token, VEKA_HIERARCHY_PRIMARY)), 56, 56),
                       x, y);
}

static VekaElement *cell(int mode, float angle) {
    /* A gradient takes fixed colors in C (those of the tokens Yellow and Teal in light mode). */
    VekaColor colors[] = {veka_hex(0xFFCC00), veka_hex(0x30B0C7)};
    VekaElement *background = veka_fill_paint(
        veka_rounded_rect(12),
        veka_linear_gradient(colors, 2, VEKA_UNIT_TOP_LEADING, VEKA_UNIT_BOTTOM_TRAILING));
    VekaElement *circles[] = {circle("Pink", -14, -8), circle("Indigo", 14, 8)};
    VekaElement *pattern = veka_blend_mode(veka_rotation_effect(veka_zstack(circles, 2), angle), (VekaBlendMode)mode);
    VekaElement *layers[] = {background, pattern};
    /* The blend stays in the box (cut-outs do not pierce the window). */
    VekaElement *square = veka_compositing_group(veka_frame(veka_zstack(layers, 2), 120, 96));
    VekaElement *rows[] = {square, veka_font(veka_text(NAMES[mode]), VEKA_FONT_CAPTION)};
    return veka_vstack(6, rows, 2);
}

static VekaElement *opacity(bool group) {
    VekaElement *circles[] = {
        veka_offset(veka_frame(veka_fill_paint(veka_circle(), veka_token("Blue", VEKA_HIERARCHY_PRIMARY)), 60, 60), -18, 0),
        veka_offset(veka_frame(veka_fill_paint(veka_circle(), veka_token("Blue", VEKA_HIERARCHY_PRIMARY)), 60, 60), 18, 0),
    };
    VekaElement *pair = veka_frame(veka_zstack(circles, 2), 120, 64);
    if (group) {
        pair = veka_compositing_group(pair);
    }
    VekaElement *rows[] = {
        veka_opacity(pair, 0.5f),
        veka_font(veka_text(group ? "compositing_group + opacity(0.5)" : "opacity(0.5)"), VEKA_FONT_CAPTION),
    };
    return veka_vstack(6, rows, 2);
}

static VekaElement *body(VekaContext *cx, void *user) {
    BlendModes *f = user;
    float angle = (float)veka_state_get_number(cx, f->turn);
    VekaElement *rows[5];
    VekaElement *title[] = {veka_font(veka_text("Blend modes"), VEKA_FONT_TITLE2),
                            veka_button("Rotate", spin, f)};
    rows[0] = veka_hstack(16, title, 2);
    for (int r = 0; r < 3; r++) {
        VekaElement *cells[7];
        for (int c = 0; c < 7; c++) {
            cells[c] = cell(r * 7 + c, angle);
        }
        rows[1 + r] = veka_hstack(10, cells, 7);
    }
    VekaElement *pairs[] = {opacity(false), opacity(true)};
    rows[4] = veka_hstack(40, pairs, 2);
    VekaElement *layers[] = {
        veka_fill_paint(veka_rectangle(), veka_token("WindowBackground", VEKA_HIERARCHY_PRIMARY)),
        veka_padding(veka_vstack(16, rows, 5), 24),
    };
    return veka_zstack(layers, 2);
}

int main(void) {
    BlendModes f = {0};
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Blend modes in C", 980, 600, setup, body, &f);
    int code = veka_app_run(app);
    if (code != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
