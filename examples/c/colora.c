/*
 * Colora in C: theme tokens, the five gradients, a theme of our own, light and dark mode and the color
 * adjustments. The same view as crates/veka/examples/colora.rs.
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <stdio.h>

#include "veka.h"

typedef struct {
    VekaState *mode; /* 0 = as the system, 1 = light, 2 = dark */
    VekaState *gray;
    VekaTheme *brand;
} Colora;

static void change_mode(VekaContext *cx, void *user) {
    Colora *c = user;
    veka_state_set_int(cx, c->mode, (veka_state_get_int(cx, c->mode) + 1) % 3);
}

static void toggle_gray(VekaContext *cx, void *user) {
    Colora *c = user;
    veka_state_set_bool(cx, c->gray, !veka_state_get_bool(cx, c->gray));
}

static void nothing(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
}

static void setup(VekaContext *cx, void *user) {
    Colora *c = user;
    c->mode = veka_state_new_int(cx, 0);
    c->gray = veka_state_new_bool(cx, false);
}

/* A token as a gradient stop. */
static VekaStop token(const char *name, float position) {
    VekaStop s = {veka_rgba(0, 0, 0, 0), name, VEKA_HIERARCHY_PRIMARY, position};
    return s;
}

static VekaElement *swatches(void) {
    static const char *const palette[] = {"Red",  "Orange", "Yellow", "Green",  "Mint", "Teal",
                                          "Cyan", "Blue",   "Indigo", "Purple", "Pink", "Brown"};
    VekaElement *dots[12];
    for (int i = 0; i < 12; i++) {
        dots[i] = veka_frame(veka_fill_paint(veka_circle(), veka_token(palette[i], VEKA_HIERARCHY_PRIMARY)),
                             28, 28);
    }
    return veka_hstack(8, dots, 12);
}

static VekaElement *card(const char *title, VekaPaint *paint) {
    VekaElement *rows[] = {
        veka_frame(veka_fill_paint(veka_rounded_rect(14), paint), 112, 84),
        veka_font(veka_text(title), VEKA_FONT_FOOTNOTE),
    };
    return veka_vstack(6, rows, 2);
}

static VekaElement *gradients(void) {
    /* Gradients of tokens: temporary colors, then stops replaced by tokens. */
    VekaColor two[2] = {0};
    VekaStop blue_purple[] = {token("Blue", 0), token("Purple", 1)};
    VekaPaint *linear = veka_paint_stops(
        veka_linear_gradient(two, 2, VEKA_UNIT_TOP_LEADING, VEKA_UNIT_BOTTOM_TRAILING), blue_purple, 2);

    VekaStop fire[] = {token("Yellow", 0), token("Orange", 0.5f), token("Red", 1)};
    VekaPaint *radial = veka_paint_stops(veka_radial_gradient(two, 2, VEKA_UNIT_CENTER, 0, 60), fire, 3);

    VekaColor sky[] = {veka_hex(0xFFFFFF), veka_hex(0x5AC8FA), veka_hex(0x0040DD)};
    VekaPaint *elliptical = veka_elliptical_gradient(sky, 3, VEKA_UNIT_CENTER, 0, 1);

    VekaStop arc[] = {token("Red", 0),      token("Yellow", 1.0f / 6), token("Green", 2.0f / 6),
                      token("Cyan", 0.5f),  token("Blue", 4.0f / 6),   token("Purple", 5.0f / 6),
                      token("Red", 1)};
    VekaPaint *angular = veka_paint_stops(veka_angular_gradient(two, 2, VEKA_UNIT_CENTER, 0, 360), arc, 7);

    VekaColor mesh_colors[] = {
        veka_hex(0xFF2D55), veka_hex(0xFF9500), veka_hex(0xFFCC00),
        veka_hex(0xAF52DE), veka_hex(0xFFFFFF), veka_hex(0x34C759),
        veka_hex(0x5856D6), veka_hex(0x007AFF), veka_hex(0x00C7BE),
    };
    VekaPaint *mesh = veka_mesh_gradient(3, 3, NULL, mesh_colors);

    VekaElement *cards[] = {
        card("Linear", linear), card("Radial", radial),   card("Elliptical", elliptical),
        card("Angular", angular), card("Mesh", mesh),
    };
    return veka_hstack(12, cards, 5);
}

static VekaTheme *brand(void) {
    VekaTheme *t = veka_theme_new("Brand", NULL);
    veka_theme_set_color(t, "Tint", veka_solid(veka_hex(0xFF6A00)), veka_solid(veka_hex(0xFF8A33)));
    VekaColor light[] = {veka_hex(0xFF6A00), veka_hex(0xFF2D55)};
    VekaColor dark[] = {veka_hex(0x7A2E00), veka_hex(0x4A0018)};
    veka_theme_set_color(t, "Brand.Banner",
                         veka_linear_gradient(light, 2, VEKA_UNIT_LEADING, VEKA_UNIT_TRAILING),
                         veka_linear_gradient(dark, 2, VEKA_UNIT_LEADING, VEKA_UNIT_TRAILING));
    return t;
}

static VekaElement *section(const char *title, VekaElement *content) {
    VekaElement *rows[] = {veka_font(veka_text(title), VEKA_FONT_HEADLINE), content};
    return veka_vstack(8, rows, 2);
}

/* Applies the chosen mode (0: the system's). */
static VekaElement *with_mode(VekaElement *e, int64_t mode) {
    if (mode == 1) return veka_color_scheme(e, VEKA_COLOR_SCHEME_LIGHT);
    if (mode == 2) return veka_color_scheme(e, VEKA_COLOR_SCHEME_DARK);
    return e;
}

static VekaElement *body(VekaContext *cx, void *user) {
    Colora *c = user;
    int64_t mode = veka_state_get_int(cx, c->mode);
    bool gray = veka_state_get_bool(cx, c->gray);
    const char *label = mode == 0 ? "Mode: system" : mode == 1 ? "Mode: light" : "Mode: dark";

    VekaElement *theme_items[] = {
        veka_button("Submit", nothing, NULL),
        veka_frame(veka_fill_paint(veka_capsule(), veka_token("Brand.Banner", VEKA_HIERARCHY_PRIMARY)), 160, 36),
    };
    VekaElement *buttons[] = {
        veka_button(label, change_mode, c),
        veka_button(gray ? "Colors" : "Grayscale", toggle_gray, c),
    };
    VekaElement *rows[] = {
        veka_font(veka_text("Colora"), VEKA_FONT_LARGE_TITLE),
        section("Tokens", swatches()),
        section("Gradients (Oklab)", gradients()),
        section("\"Brand\" theme on this part", veka_theme(veka_hstack(12, theme_items, 2), c->brand)),
        veka_hstack(12, buttons, 2),
    };
    VekaElement *content = with_mode(veka_padding(veka_vstack(20, rows, 5), 24), mode);
    if (gray) content = veka_grayscale(content, 1);

    /* The background of the whole window follows the chosen mode. */
    VekaElement *background = with_mode(veka_fill_paint(veka_rectangle(), veka_token("WindowBackground", VEKA_HIERARCHY_PRIMARY)), mode);
    VekaElement *layers[] = {background, content};
    return veka_zstack(layers, 2);
}

int main(void) {
    Colora c = {0};
    c.brand = brand();
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Colora", 680, 520, setup, body, &c);
    int code = veka_app_run(app);
    veka_theme_free(c.brand);
    if (code != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
