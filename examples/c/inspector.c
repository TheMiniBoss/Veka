/*
 * An object inspector, in C (step 14): a menu with sections, a submenu and shortcuts; a right click to copy
 * or paste the name; the color with its components in the row; a shortcut to record; the curve of the frames
 * with the tooltip of the hovered point; an object to drag onto a room, with the label of the drop near the
 * cursor. As crates/veka/examples/inspector.rs.
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <stdio.h>
#include <string.h>

#include "veka.h"

typedef struct {
    VekaState *name;
    VekaState *color;
    VekaState *shortcut;
    VekaState *hovered;
    VekaState *attached;
    VekaState *last;
    VekaState *grid;
} Inspector;

static const float IMAGES[] = {16.4f, 16.9f, 17.1f, 33.2f, 16.6f, 16.8f, 18.0f, 16.5f};

/* The states of the view, always declared in the same order. */
static void setup(VekaContext *cx, void *user) {
    Inspector *s = user;
    s->name = veka_state_new_string(cx, "Lamp");
    s->color = veka_state_new_color(cx, veka_rgb(1.0f, 0.8f, 0.3f));
    s->shortcut = veka_state_new_string(cx, "ctrl+l");
    s->hovered = veka_state_new_int(cx, -1);
    s->attached = veka_state_new_string(cx, "Nothing attached");
    s->last = veka_state_new_string(cx, "No action");
    s->grid = veka_state_new_bool(cx, true);
}

static void lamp(VekaContext *cx, void *user) {
    veka_state_set_string(cx, ((Inspector *)user)->name, "Lamp");
}

static void camera(VekaContext *cx, void *user) {
    veka_state_set_string(cx, ((Inspector *)user)->name, "Camera");
}

static void red(VekaContext *cx, void *user) {
    veka_state_set_color(cx, ((Inspector *)user)->color, veka_rgb(1.0f, 0.25f, 0.2f));
}

static void blue(VekaContext *cx, void *user) {
    veka_state_set_color(cx, ((Inspector *)user)->color, veka_rgb(0.2f, 0.45f, 1.0f));
}

static void duplicate(VekaContext *cx, void *user) {
    Inspector *s = user;
    char text[128];
    snprintf(text, sizeof text, "Duplicate %s", veka_state_get_string(cx, s->name));
    veka_state_set_string(cx, s->last, text);
}

static void copy(VekaContext *cx, void *user) {
    veka_clipboard_set_text(veka_state_get_string(cx, ((Inspector *)user)->name));
}

static void paste(VekaContext *cx, void *user) {
    veka_state_set_string(cx, ((Inspector *)user)->name, veka_clipboard_text());
}

/* The name of the dragged object (its bytes do not end with a zero). */
static void name_of(const VekaDragItem *items, size_t count, char *out, size_t size) {
    size_t n = count > 0 ? items[0].len : 0;
    if (n >= size) {
        n = size - 1;
    }
    if (n > 0) {
        memcpy(out, items[0].data, n);
    }
    out[n] = '\0';
}

static void dropped(VekaContext *cx, const VekaDragItem *items, size_t count, float x, float y, void *user) {
    (void)x;
    (void)y;
    char name[64], text[128];
    name_of(items, count, name, sizeof name);
    snprintf(text, sizeof text, "%s attached to Room", name);
    veka_state_set_string(cx, ((Inspector *)user)->attached, text);
}

static void refuse(VekaContext *cx, const VekaDragItem *items, size_t count, float x, float y, void *user) {
    (void)items;
    (void)count;
    (void)x;
    (void)y;
    veka_state_set_string(cx, ((Inspector *)user)->attached, "?");
}

static const char *label(const VekaDragItem *items, size_t count, float x, float y, bool *refused,
                         void *user) {
    (void)x;
    (void)y;
    (void)refused;
    (void)user;
    static char text[128];
    char name[64];
    name_of(items, count, name, sizeof name);
    snprintf(text, sizeof text, "Attach %s to Room", name);
    return text;
}

static const char *locked(const VekaDragItem *items, size_t count, float x, float y, bool *refused,
                          void *user) {
    (void)items;
    (void)count;
    (void)x;
    (void)y;
    (void)user;
    *refused = true;
    return "This group is locked";
}

static VekaElement *body(VekaContext *cx, void *user) {
    Inspector *s = user;
    static const char *const OBJECT[] = {"object"};

    VekaElement *create[] = {veka_button("Lamp", lamp, s), veka_button("Camera", camera, s)};
    VekaElement *colors[] = {veka_button("Red", red, s), veka_button("Blue", blue, s)};
    VekaElement *rows[] = {
        veka_section("Create", NULL, create, 2),
        veka_menu("Color", colors, 2),
        veka_toggle("Grid", s->grid),
        veka_divider(),
        veka_keyboard_shortcut(veka_button("Duplicate", duplicate, s), "d", VEKA_MODIFIER_COMMAND),
    };
    VekaElement *top[] = {
        veka_menu("Object", rows, sizeof rows / sizeof rows[0]),
        veka_spacer(),
        veka_font(veka_text(veka_state_get_string(cx, s->last)), VEKA_FONT_FOOTNOTE),
    };

    VekaElement *name_menu[] = {veka_button("Copy the name", copy, s), veka_button("Paste the name", paste, s)};
    VekaElement *shortcut[] = {veka_text("Shortcut"), veka_spacer(), veka_shortcut_recorder(s->shortcut)};

    VekaChartSeries series = {IMAGES, sizeof IMAGES / sizeof IMAGES[0], veka_rgb(0.0f, 0.48f, 1.0f)};
    VekaChartStyle style = veka_chart_style();
    style.area = true;
    style.has_rule = true;
    style.rule = 16.7f;
    style.grid = veka_state_get_bool(cx, s->grid) ? 4 : 0;
    int64_t hovered = veka_state_get_int(cx, s->hovered);
    char hint[32];
    if (hovered < 0) {
        snprintf(hint, sizeof hint, "Hover the curve");
    } else {
        snprintf(hint, sizeof hint, "Frame %lld", (long long)hovered);
    }

    const char *name = veka_state_get_string(cx, s->name);
    VekaColor background = veka_rgb(0.9f, 0.9f, 0.92f);
    VekaElement *object = veka_draggable(veka_background(veka_padding(veka_text(name), 10), background), "object",
                                         (const uint8_t *)name, strlen(name));
    VekaElement *room = veka_drop_destination(veka_background(veka_frame(veka_text("Room"), 110, 44), background),
                                              OBJECT, 1, dropped, NULL, s);
    VekaElement *lock = veka_drop_destination(
        veka_background(veka_frame(veka_text("Locked"), 110, 44), background), OBJECT, 1, refuse, NULL, s);
    VekaElement *drag[] = {object, veka_drop_hint(room, label, s), veka_drop_hint(lock, locked, s)};

    VekaElement *view[] = {
        veka_hstack(8, top, 3),
        veka_context_menu(veka_text_field("Name", s->name), name_menu, 2),
        veka_color_picker_inline("Color", s->color, true, VEKA_CHANNEL_RANGE_BYTE),
        veka_hstack(8, shortcut, 3),
        veka_frame(veka_chart_ex(&series, 1, &style, s->hovered, true), -1, 90),
        veka_font(veka_text(hint), VEKA_FONT_FOOTNOTE),
        veka_hstack(16, drag, 3),
        veka_text(veka_state_get_string(cx, s->attached)),
    };
    return veka_padding(veka_vstack_aligned(12, VEKA_ALIGNMENT_LEADING, view, sizeof view / sizeof view[0]), 20);
}

int main(void) {
    Inspector s = {0};
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Inspector", 560, 640, setup, body, &s);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
