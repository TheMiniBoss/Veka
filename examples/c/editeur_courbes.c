/*
 * Step 13 in C: a curve editor. Drag the handles, drag a point from the palette onto the grid, zoom
 * with the wheel or a pinch, reorder the points in the list, and rest the pointer on a control for its
 * tooltip. Text and files dropped from other apps show under the grid. Same as
 * crates/veka/examples/editeur_courbes.rs and crates/veka/examples/vk/editeur_courbes.vk.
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
    int64_t prochain;
    int64_t choisi; /* -1: no handle is dragged. */
    float zoom, zoom_debut;
    VekaState *version;
    VekaState *cible;
    VekaState *message;
} Editeur;

static void changed(VekaContext *cx, Editeur *e) {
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

static void dessin(VekaCanvasCtx *ctx, float width, float height, void *user) {
    Editeur *e = user;
    float z = e->zoom, pas = 40.0f * z;
    for (float x = 0; x <= width; x += pas) line(ctx, x, 0, x, height, "Separator", NULL);
    for (float y = 0; y <= height; y += pas) line(ctx, 0, y, width, y, "Separator", NULL);

    VekaStrokeStyle trait = veka_stroke_style(3);
    trait.cap = VEKA_LINE_CAP_ROUND;
    float dash[] = {3, 3};
    VekaStrokeStyle tirets = veka_stroke_style(1);
    tirets.dash = dash;
    tirets.dash_count = 2;
    for (int i = 0; i + 1 < e->n; i++) {
        /* Catmull-Rom through the points, as Bézier segments. */
        Pt a = e->points[i > 0 ? i - 1 : 0], b = e->points[i], c = e->points[i + 1];
        Pt d = e->points[i + 2 < e->n ? i + 2 : e->n - 1];
        float c1x = (b.x + (c.x - a.x) / 6) * z, c1y = (b.y + (c.y - a.y) / 6) * z;
        float c2x = (c.x - (d.x - b.x) / 6) * z, c2y = (c.y - (d.y - b.y) / 6) * z;
        VekaPath *p = veka_path_new();
        veka_path_move_to(p, b.x * z, b.y * z);
        veka_path_cubic_to(p, c1x, c1y, c2x, c2y, c.x * z, c.y * z);
        veka_canvas_stroke_paint(ctx, p, veka_token("Blue", VEKA_HIERARCHY_PRIMARY), &trait);
        veka_path_free(p);
        line(ctx, b.x * z, b.y * z, c1x, c1y, "Gray", &tirets);
        line(ctx, c.x * z, c.y * z, c2x, c2y, "Gray", &tirets);
        dot(ctx, c1x, c1y, 3, "Gray");
        dot(ctx, c2x, c2y, 3, "Gray");
    }
    VekaStrokeStyle bord = veka_stroke_style(2);
    for (int i = 0; i < e->n; i++) {
        Pt p = e->points[i];
        dot(ctx, p.x * z, p.y * z, 7, p.id == e->choisi ? "Orange" : "Blue");
        VekaPath *c = veka_path_circle(p.x * z, p.y * z, 7);
        veka_canvas_stroke(ctx, c, veka_rgb(1, 1, 1), &bord);
        veka_path_free(c);
    }
}

/* --- Actions ------------------------------------------------------------------------------- */

static void glisse(VekaContext *cx, const VekaDragValue *v, void *user) {
    Editeur *e = user;
    float z = e->zoom;
    if (e->choisi < 0) {
        for (int i = 0; i < e->n; i++) {
            if (hypotf(e->points[i].x * z - v->start_x, e->points[i].y * z - v->start_y) < 12) {
                e->choisi = e->points[i].id;
                break;
            }
        }
    }
    for (int i = 0; i < e->n; i++) {
        if (e->points[i].id == e->choisi) {
            e->points[i].x = v->x / z;
            e->points[i].y = v->y / z;
            changed(cx, e);
        }
    }
}

static void lache(VekaContext *cx, const VekaDragValue *v, void *user) {
    (void)v;
    Editeur *e = user;
    e->choisi = -1;
    changed(cx, e);
}

static void pince(VekaContext *cx, float magnification, float x, float y, void *user) {
    (void)x;
    (void)y;
    Editeur *e = user;
    e->zoom = clampf(e->zoom_debut * magnification, 0.25f, 4);
    changed(cx, e);
}

static void pince_finie(VekaContext *cx, float magnification, float x, float y, void *user) {
    (void)cx;
    (void)magnification;
    (void)x;
    (void)y;
    Editeur *e = user;
    e->zoom_debut = e->zoom;
}

static void molette(VekaContext *cx, float x, float y, float dx, float dy, uint32_t phase, void *user) {
    (void)x;
    (void)y;
    (void)dx;
    (void)phase;
    Editeur *e = user;
    e->zoom = e->zoom_debut = clampf(e->zoom * (1 - dy / 200), 0.25f, 4);
    changed(cx, e);
}

static void depose(VekaContext *cx, const VekaDragItem *items, size_t count, float x, float y, void *user) {
    Editeur *e = user;
    if (count == 0) return;
    if (strcmp(items[0].kind, KIND_POINT) == 0) {
        if (e->n == MAX_POINTS) return;
        e->points[e->n++] = (Pt){e->prochain++, x / e->zoom, y / e->zoom};
        changed(cx, e);
    } else {
        char texte[512];
        snprintf(texte, sizeof texte, "Dropped: %.*s", (int)(items[0].len < 480 ? items[0].len : 480),
                 (const char *)items[0].data);
        veka_state_set_string(cx, e->message, texte);
    }
}

static void vise(VekaContext *cx, bool targeted, void *user) {
    Editeur *e = user;
    veka_state_set_bool(cx, e->cible, targeted);
}

static void deplace(VekaContext *cx, const int64_t *ids, size_t count, int64_t autre, bool apres, void *user) {
    Editeur *e = user;
    Pt deplaces[MAX_POINTS], reste[MAX_POINTS];
    int nd = 0, nr = 0;
    for (int i = 0; i < e->n; i++) {
        bool bouge = false;
        for (size_t j = 0; j < count; j++) bouge |= ids[j] == e->points[i].id;
        if (bouge) {
            deplaces[nd++] = e->points[i];
        } else {
            reste[nr++] = e->points[i];
        }
    }
    int n = 0;
    for (int i = 0; i < nr; i++) {
        bool ici = reste[i].id == autre;
        if (ici && apres) e->points[n++] = reste[i];
        if (ici)
            for (int j = 0; j < nd; j++) e->points[n++] = deplaces[j];
        if (!(ici && apres)) e->points[n++] = reste[i];
    }
    e->n = n;
    changed(cx, e);
}

static void zoom_normal(VekaContext *cx, void *user) {
    Editeur *e = user;
    e->zoom = e->zoom_debut = 1;
    changed(cx, e);
}

static void effacer(VekaContext *cx, void *user) {
    Editeur *e = user;
    e->n = 0;
    e->choisi = -1;
    changed(cx, e);
}

/* --- Views --------------------------------------------------------------------------------- */

static VekaElement *ligne(VekaContext *cx, size_t i, void *user) {
    (void)cx;
    Editeur *e = user;
    char texte[64];
    Pt p = e->points[i];
    snprintf(texte, sizeof texte, "#%lld  %d, %d", (long long)p.id, (int)p.x, (int)p.y);
    return veka_id(veka_text(texte), p.id);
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

static VekaElement *taille(VekaElement *el, const char *name, double v) {
    VekaParam p[] = {{name, veka_number(v)}};
    return veka_modifier(el, "frame", p, 1);
}

static void setup(VekaContext *cx, void *user) {
    Editeur *e = user;
    e->version = veka_state_new_int(cx, 0);
    e->cible = veka_state_new_bool(cx, false);
    e->message = veka_state_new_string(cx, "Drop a point, a text or a file on the grid");
}

static VekaElement *body(VekaContext *cx, void *user) {
    Editeur *e = user;
    veka_state_get_int(cx, e->version);

    const char *point = "point";
    /* A drawn dot: not every font has U+25CF. */
    VekaElement *puce[] = {
        veka_frame(veka_fill_paint(veka_circle(), veka_token("Blue", VEKA_HIERARCHY_PRIMARY)), 10, 10),
        veka_text("Point"),
    };
    VekaElement *chip = veka_background_paint(veka_padding(veka_hstack(6, puce, 2), 8),
                                              veka_token("Fill", VEKA_HIERARCHY_PRIMARY));
    chip = veka_help(veka_draggable(chip, KIND_POINT, (const uint8_t *)point, strlen(point)),
                     "Drag onto the grid to add a point");
    char zoom[32];
    snprintf(zoom, sizeof zoom, "Zoom %d %%", (int)lroundf(e->zoom * 100));
    VekaElement *rangees[] = {veka_for_each((size_t)e->n, ligne, e)};
    VekaElement *liste = veka_list(NULL, rangees, 1);
    liste = veka_help(taille(veka_on_move(liste, deplace, e), "height", 180),
                      "Drag a row to change the order of the points");
    VekaElement *palette[] = {
        veka_font(veka_text("Palette"), VEKA_FONT_HEADLINE),
        chip,
        veka_text(zoom),
        veka_help(veka_button("Reset zoom", zoom_normal, e), "Back to 100 %"),
        veka_help(veka_button("Clear", effacer, e), "Removes every point"),
        veka_font(veka_text("Points"), VEKA_FONT_HEADLINE),
        liste,
    };
    VekaElement *gauche = taille(veka_vstack_aligned(10, VEKA_ALIGNMENT_LEADING, palette, 7), "width", 180);

    const char *sortes[] = {KIND_POINT, "text", "file"};
    bool cible = veka_state_get_bool(cx, e->cible);
    VekaElement *grille = flex(veka_canvas(dessin, e), 320, 320);
    grille = veka_background_paint(grille, veka_token(cible ? "Selection" : "Fill", VEKA_HIERARCHY_PRIMARY));
    grille = veka_drag_gesture(grille, 0, glisse, lache, VEKA_GESTURE_PRIORITY_NORMAL, e);
    grille = veka_magnify_gesture(grille, pince, pince_finie, e);
    grille = veka_on_scroll_wheel(grille, molette, e);
    grille = veka_drop_destination(grille, sortes, 3, depose, vise, e);
    grille = veka_help(grille, "Drag a handle to move it; wheel or pinch to zoom");
    VekaElement *droite[] = {
        grille,
        veka_foreground_paint(veka_text(veka_state_get_string(cx, e->message)),
                              veka_token("Gray", VEKA_HIERARCHY_PRIMARY)),
    };
    VekaElement *colonnes[] = {gauche, veka_vstack_aligned(8, VEKA_ALIGNMENT_LEADING, droite, 2)};
    return veka_padding(veka_hstack(16, colonnes, 2), 16);
}

int main(void) {
    Editeur e = {
        .points = {{1, 40, 160}, {2, 140, 60}, {3, 260, 180}, {4, 360, 80}},
        .n = 4,
        .prochain = 5,
        .choisi = -1,
        .zoom = 1,
        .zoom_debut = 1,
    };
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Curve editor (C)", 900, 600, setup, body, &e);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka : %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
