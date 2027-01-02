/*
 * Step 13 in C: a curve editor. Drag the handles, drag a point from the palette onto the grid, zoom
 * with the wheel or a pinch, reorder the points in the list, and rest the pointer on a control for its
 * tooltip. Text and files dropped from other apps show under the grid. Same as
 * crates/veka/examples/curve_editor.rs and crates/veka/examples/vk/curve_editor.vk.
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "veka.h"

#define MAX_POINTS 64
#define KIND_POINT "veka/point"

typedef struct {
    int64_t id;
    float x, y;
} Pt;

typedef struct {
    /* The points live here; the `version` state only rebuilds the view. */
    Pt points[MAX_POINTS];
    int n;
    int64_t next_id;
    int64_t chosen; /* -1: no handle is dragged. */
    float zoom, zoom_start;
    VekaState *version;
    VekaState *target;
    VekaState *message;
} Editor;

static void changed(VekaContext *cx, Editor *e) {
    veka_state_set_int(cx, e->version, veka_state_get_int(cx, e->version) + 1);
}

static float clampf(float v, float lo, float hi) {
    return v < lo ? lo : v > hi ? hi : v;
}

/* --- Drawing ------------------------------------------------------------------------------- */

static void line(VekaCanvasCtx *ctx, float x0, float y0, float x1, float y1, const char *token,
                 const VekaStrokeStyle *style) {
    VekaPath *p = veka_path_new();
    veka_path_move_to(p, x0, y0);
    veka_path_line_to(p, x1, y1);
    veka_canvas_stroke_paint(ctx, p, veka_token(token, VEKA_HIERARCHY_PRIMARY), style);
    veka_path_free(p);
}

static void dot(VekaCanvasCtx *ctx, float x, float y, float r, const char *token) {
    VekaPath *p = veka_path_circle(x, y, r);
    veka_canvas_fill_paint(ctx, p, veka_token(token, VEKA_HIERARCHY_PRIMARY), VEKA_FILL_RULE_NON_ZERO);
    veka_path_free(p);
}

static void drawing(VekaCanvasCtx *ctx, float width, float height, void *user) {
    Editor *e = user;
    float z = e->zoom, step = 40.0f * z;
    for (float x = 0; x <= width; x += step) line(ctx, x, 0, x, height, "Separator", NULL);
    for (float y = 0; y <= height; y += step) line(ctx, 0, y, width, y, "Separator", NULL);

    VekaStrokeStyle line_style = veka_stroke_style(3);
    line_style.cap = VEKA_LINE_CAP_ROUND;
    float dash[] = {3, 3};
    VekaStrokeStyle dashes = veka_stroke_style(1);
    dashes.dash = dash;
    dashes.dash_count = 2;
    for (int i = 0; i + 1 < e->n; i++) {
        /* Catmull-Rom through the points, as Bézier segments. */
        Pt a = e->points[i > 0 ? i - 1 : 0], b = e->points[i], c = e->points[i + 1];
        Pt d = e->points[i + 2 < e->n ? i + 2 : e->n - 1];
        float c1x = (b.x + (c.x - a.x) / 6) * z, c1y = (b.y + (c.y - a.y) / 6) * z;
        float c2x = (c.x - (d.x - b.x) / 6) * z, c2y = (c.y - (d.y - b.y) / 6) * z;
        VekaPath *p = veka_path_new();
        veka_path_move_to(p, b.x * z, b.y * z);
        veka_path_cubic_to(p, c1x, c1y, c2x, c2y, c.x * z, c.y * z);
        veka_canvas_stroke_paint(ctx, p, veka_token("Blue", VEKA_HIERARCHY_PRIMARY), &line_style);
        veka_path_free(p);
        line(ctx, b.x * z, b.y * z, c1x, c1y, "Gray", &dashes);
        line(ctx, c.x * z, c.y * z, c2x, c2y, "Gray", &dashes);
        dot(ctx, c1x, c1y, 3, "Gray");
        dot(ctx, c2x, c2y, 3, "Gray");
    }
    VekaStrokeStyle edge = veka_stroke_style(2);
    for (int i = 0; i < e->n; i++) {
        Pt p = e->points[i];
        dot(ctx, p.x * z, p.y * z, 7, p.id == e->chosen ? "Orange" : "Blue");
        VekaPath *c = veka_path_circle(p.x * z, p.y * z, 7);
        veka_canvas_stroke(ctx, c, veka_rgb(1, 1, 1), &edge);
        veka_path_free(c);
    }
}

/* --- Actions ------------------------------------------------------------------------------- */

static void dragged(VekaContext *cx, const VekaDragValue *v, void *user) {
    Editor *e = user;
    float z = e->zoom;
    if (e->chosen < 0) {
        for (int i = 0; i < e->n; i++) {
            if (hypotf(e->points[i].x * z - v->start_x, e->points[i].y * z - v->start_y) < 12) {
                e->chosen = e->points[i].id;
                break;
            }
        }
    }
    for (int i = 0; i < e->n; i++) {
        if (e->points[i].id == e->chosen) {
            e->points[i].x = v->x / z;
            e->points[i].y = v->y / z;
            changed(cx, e);
        }
    }
}

static void released(VekaContext *cx, const VekaDragValue *v, void *user) {
    (void)v;
    Editor *e = user;
    e->chosen = -1;
    changed(cx, e);
}

static void pinched(VekaContext *cx, float magnification, float x, float y, void *user) {
    (void)x;
    (void)y;
    Editor *e = user;
    e->zoom = clampf(e->zoom_start * magnification, 0.25f, 4);
    changed(cx, e);
}

static void pinch_ended(VekaContext *cx, float magnification, float x, float y, void *user) {
    (void)cx;
    (void)magnification;
    (void)x;
    (void)y;
    Editor *e = user;
    e->zoom_start = e->zoom;
}

static void wheel(VekaContext *cx, float x, float y, float dx, float dy, uint32_t phase, void *user) {
    (void)x;
    (void)y;
    (void)dx;
    (void)phase;
    Editor *e = user;
    e->zoom = e->zoom_start = clampf(e->zoom * (1 - dy / 200), 0.25f, 4);
    changed(cx, e);
}

static void dropped(VekaContext *cx, const VekaDragItem *items, size_t count, float x, float y, void *user) {
    Editor *e = user;
    if (count == 0) return;
    if (strcmp(items[0].kind, KIND_POINT) == 0) {
        if (e->n == MAX_POINTS) return;
        e->points[e->n++] = (Pt){e->next_id++, x / e->zoom, y / e->zoom};
        changed(cx, e);
    } else {
        char text[512];
        snprintf(text, sizeof text, "Dropped: %.*s", (int)(items[0].len < 480 ? items[0].len : 480),
                 (const char *)items[0].data);
        veka_state_set_string(cx, e->message, text);
    }
}

static void aimed(VekaContext *cx, bool targeted, void *user) {
    Editor *e = user;
    veka_state_set_bool(cx, e->target, targeted);
}

static void reordered(VekaContext *cx, const int64_t *ids, size_t count, int64_t other, bool after, void *user) {
    Editor *e = user;
    Pt moved_points[MAX_POINTS], rest[MAX_POINTS];
    int nd = 0, nr = 0;
    for (int i = 0; i < e->n; i++) {
        bool moved = false;
        for (size_t j = 0; j < count; j++) moved |= ids[j] == e->points[i].id;
        if (moved) {
            moved_points[nd++] = e->points[i];
        } else {
            rest[nr++] = e->points[i];
        }
    }
    int n = 0;
    for (int i = 0; i < nr; i++) {
        bool here = rest[i].id == other;
        if (here && after) e->points[n++] = rest[i];
        if (here)
            for (int j = 0; j < nd; j++) e->points[n++] = moved_points[j];
        if (!(here && after)) e->points[n++] = rest[i];
    }
    e->n = n;
    changed(cx, e);
}

static void reset_zoom(VekaContext *cx, void *user) {
    Editor *e = user;
    e->zoom = e->zoom_start = 1;
    changed(cx, e);
}

static void clear(VekaContext *cx, void *user) {
    Editor *e = user;
    e->n = 0;
    e->chosen = -1;
    changed(cx, e);
}

/* --- Views --------------------------------------------------------------------------------- */

static VekaElement *row(VekaContext *cx, size_t i, void *user) {
    (void)cx;
    Editor *e = user;
    char text[64];
    Pt p = e->points[i];
    snprintf(text, sizeof text, "#%lld  %d, %d", (long long)p.id, (int)p.x, (int)p.y);
    return veka_id(veka_text(text), p.id);
}

static VekaElement *flex(VekaElement *el, double min_w, double min_h) {
    VekaParam p[] = {
        {"minWidth", veka_number(min_w)},
        {"maxWidth", veka_number(INFINITY)},
        {"minHeight", veka_number(min_h)},
        {"maxHeight", veka_number(INFINITY)},
    };
    return veka_modifier(el, "frame", p, 4);
}

static VekaElement *size(VekaElement *el, const char *name, double v) {
    VekaParam p[] = {{name, veka_number(v)}};
    return veka_modifier(el, "frame", p, 1);
}

static void setup(VekaContext *cx, void *user) {
    Editor *e = user;
    e->version = veka_state_new_int(cx, 0);
    e->target = veka_state_new_bool(cx, false);
    e->message = veka_state_new_string(cx, "Drop a point, a text or a file on the grid");
}

static VekaElement *body(VekaContext *cx, void *user) {
    Editor *e = user;
    veka_state_get_int(cx, e->version);

    const char *point = "point";
    /* A drawn dot: not every font has U+25CF. */
    VekaElement *bullet[] = {
        veka_frame(veka_fill_paint(veka_circle(), veka_token("Blue", VEKA_HIERARCHY_PRIMARY)), 10, 10),
        veka_text("Point"),
    };
    VekaElement *chip = veka_background_paint(veka_padding(veka_hstack(6, bullet, 2), 8),
                                              veka_token("Fill", VEKA_HIERARCHY_PRIMARY));
    chip = veka_help(veka_draggable(chip, KIND_POINT, (const uint8_t *)point, strlen(point)),
                     "Drag onto the grid to add a point");
    char zoom[32];
    snprintf(zoom, sizeof zoom, "Zoom %d %%", (int)lroundf(e->zoom * 100));
    VekaElement *rows[] = {veka_for_each((size_t)e->n, row, e)};
    VekaElement *list = veka_list(NULL, rows, 1);
    list = veka_help(size(veka_on_move(list, reordered, e), "height", 180),
                     "Drag a row to change the order of the points");
    VekaElement *palette[] = {
        veka_font(veka_text("Palette"), VEKA_FONT_HEADLINE),
        chip,
        veka_text(zoom),
        veka_help(veka_button("Reset zoom", reset_zoom, e), "Back to 100 %"),
        veka_help(veka_button("Clear", clear, e), "Removes every point"),
        veka_font(veka_text("Points"), VEKA_FONT_HEADLINE),
        list,
    };
    VekaElement *left = size(veka_vstack_aligned(10, VEKA_ALIGNMENT_LEADING, palette, 7), "width", 180);

    const char *kinds[] = {KIND_POINT, "text", "file"};
    bool target = veka_state_get_bool(cx, e->target);
    VekaElement *grid = flex(veka_canvas(drawing, e), 320, 320);
    grid = veka_background_paint(grid, veka_token(target ? "Selection" : "Fill", VEKA_HIERARCHY_PRIMARY));
    grid = veka_drag_gesture(grid, 0, dragged, released, VEKA_GESTURE_PRIORITY_NORMAL, e);
    grid = veka_magnify_gesture(grid, pinched, pinch_ended, e);
    grid = veka_on_scroll_wheel(grid, wheel, e);
    grid = veka_drop_destination(grid, kinds, 3, dropped, aimed, e);
    grid = veka_help(grid, "Drag a handle to move it; wheel or pinch to zoom");
    VekaElement *right[] = {
        grid,
        veka_foreground_paint(veka_text(veka_state_get_string(cx, e->message)),
                              veka_token("Gray", VEKA_HIERARCHY_PRIMARY)),
    };
    VekaElement *columns[] = {left, veka_vstack_aligned(8, VEKA_ALIGNMENT_LEADING, right, 2)};
    return veka_padding(veka_hstack(16, columns, 2), 16);
}

int main(void) {
    Editor e = {
        .points = {{1, 40, 160}, {2, 140, 60}, {3, 260, 180}, {4, 360, 80}},
        .n = 4,
        .next_id = 5,
        .chosen = -1,
        .zoom = 1,
        .zoom_start = 1,
    };
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Curve editor (C)", 900, 600, setup, body, &e);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
