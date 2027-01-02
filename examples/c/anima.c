/*
 * Anima in C: a card on a spring, a list with transitions, a dot that changes places (matched geometry) and
 * a pulse written as a timeline. In the spirit of crates/veka/examples/anima.rs.
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <stdio.h>

#include "veka.h"

typedef struct {
    VekaState *open;
    VekaState *next_id;
    VekaState *count;
    VekaState *right;
    VekaState *pulse;
    VekaTimeline *template;
    int64_t ids[32];
    int nids;
    int beats;
} Anima;

/* --- Actions ------------------------------------------------------------------------------- */

static void toggle_card(VekaContext *cx, void *user) {
    Anima *a = user;
    veka_state_set_bool(cx, a->open, !veka_state_get_bool(cx, a->open));
}

static void tap_card(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_bouncy(), toggle_card, user);
}

/* The list lives in `ids`; the state `count` only rebuilds the view. */
static void add_row(VekaContext *cx, void *user) {
    Anima *a = user;
    if (a->nids == 32) return;
    for (int i = a->nids; i > 0; i--) a->ids[i] = a->ids[i - 1];
    int64_t id = veka_state_get_int(cx, a->next_id);
    a->ids[0] = id;
    a->nids++;
    veka_state_set_int(cx, a->next_id, id + 1);
    veka_state_set_int(cx, a->count, a->nids);
}

static void remove_row(VekaContext *cx, void *user) {
    Anima *a = user;
    if (a->nids == 0) return;
    a->nids--;
    veka_state_set_int(cx, a->count, a->nids);
}

static void add(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_snappy(), add_row, user);
}

static void remove_last(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_smooth(), remove_row, user);
}

static void switch_side(VekaContext *cx, void *user) {
    Anima *a = user;
    veka_state_set_bool(cx, a->right, !veka_state_get_bool(cx, a->right));
}

static void move_dot(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_spring(0.45f, 0.75f), switch_side, user);
}

static void play(VekaContext *cx, void *user) {
    Anima *a = user;
    if (veka_timeline_is_playing(cx, a->pulse)) {
        veka_timeline_pause(cx, a->pulse);
    } else {
        veka_timeline_play(cx, a->pulse);
    }
}

static void beat(VekaContext *cx, const char *name, void *user) {
    (void)cx;
    (void)name;
    Anima *a = user;
    a->beats++;
}

/* --- Vues ---------------------------------------------------------------------------------- */

static VekaElement *card(VekaContext *cx, Anima *a) {
    bool o = veka_state_get_bool(cx, a->open);
    VekaColor colors[2] = {veka_hex(o ? 0x5856D6 : 0x007AFF), veka_hex(o ? 0xFF2D55 : 0x00C7BE)};
    VekaPaint *gradient = veka_linear_gradient(colors, 2, VEKA_UNIT_TOP_LEADING, VEKA_UNIT_BOTTOM_TRAILING);
    VekaElement *shape = veka_frame(veka_fill_paint(veka_rounded_rect(o ? 24.0f : 12.0f), gradient), o ? 300.0f : 140.0f,
                                    o ? 120.0f : 64.0f);
    VekaAnimation gentle = veka_animation_ease_in_out(0.25f);
    VekaElement *rows[] = {
        veka_on_tap(shape, tap_card, a),
        veka_animation(veka_opacity(veka_font(veka_text("Tap the card (\"bouncy\" spring)"), VEKA_FONT_FOOTNOTE),
                                    o ? 0.4f : 1.0f),
                       &gentle, o),
    };
    return veka_vstack(8, rows, 2);
}

static VekaElement *list(Anima *a) {
    VekaElement *rows[32];
    for (int i = 0; i < a->nids; i++) {
        char text[32];
        snprintf(text, sizeof text, "Item %lld", (long long)a->ids[i]);
        VekaElement *content[] = {
            veka_frame(veka_fill_paint(veka_circle(), veka_token("Accent", VEKA_HIERARCHY_PRIMARY)), 10, 10),
            veka_text(text),
        };
        VekaElement *row = veka_padding(veka_hstack(8, content, 2), 8);
        /* A capsule background, through the schema: background(paint:, shape: "capsule"). */
        VekaPaint *background = veka_token("Fill", VEKA_HIERARCHY_PRIMARY);
        VekaParam background_params[] = {{"paint", veka_paint_value(background)}, {"shape", veka_enum("capsule")}};
        row = veka_modifier(row, "background", background_params, 2);
        veka_paint_free(background);
        /* Comes down a little as it appears (rows are added first, under the buttons), and leaves by
         * shrinking. */
        VekaTransition *t = veka_transition_asymmetric(
            veka_transition_combined(veka_transition_combined(veka_transition_offset(0, -12), veka_transition_scale(0.9f)),
                                     veka_transition_opacity()),
            veka_transition_combined(veka_transition_scale(0.8f), veka_transition_opacity()));
        rows[i] = veka_id(veka_transition(row, t), a->ids[i]);
    }
    VekaElement *buttons[] = {veka_button("Add", add, a), veka_button("Remove", remove_last, a)};
    VekaElement *col[] = {veka_hstack(8, buttons, 2), veka_vstack(6, rows, (size_t)a->nids)};
    return veka_vstack(8, col, 2);
}

/* A dot that goes from one side to the other, and changes size, with matched_geometry_effect. */
static VekaElement *geometry(VekaContext *cx, Anima *a) {
    bool d = veka_state_get_bool(cx, a->right);
    VekaElement *dot = veka_id(
        veka_matched_geometry_effect(
            veka_frame(veka_fill_paint(veka_circle(), veka_token("Orange", VEKA_HIERARCHY_PRIMARY)), d ? 44.0f : 20.0f,
                       d ? 44.0f : 20.0f),
            "dot"),
        d ? 2 : 1);
    VekaElement *rail = veka_id(veka_frame(veka_fill_paint(veka_capsule(), veka_token("Fill", VEKA_HIERARCHY_PRIMARY)),
                                           180, 6),
                                0);
    VekaElement *row[2];
    if (d) {
        row[0] = rail;
        row[1] = dot;
    } else {
        row[0] = dot;
        row[1] = rail;
    }
    VekaElement *rows[] = {veka_button("Move", move_dot, a), veka_hstack(12, row, 2)};
    return veka_vstack(8, rows, 2);
}

/* A pulse: scale and opacity written as keyframes, in a loop. */
static VekaElement *pulse(VekaContext *cx, Anima *a) {
    veka_timeline_on_event(cx, a->pulse, beat, a);
    float scale = veka_timeline_value(cx, a->pulse, "scale");
    float opacity = veka_timeline_value(cx, a->pulse, "opacity");
    char text[48];
    snprintf(text, sizeof text, "Beats: %d", a->beats);
    VekaElement *heart = veka_opacity(
        veka_scale_effect(veka_frame(veka_fill_paint(veka_circle(), veka_token("Pink", VEKA_HIERARCHY_PRIMARY)), 28, 28),
                          scale),
        opacity);
    VekaElement *rows[] = {
        veka_button(veka_timeline_is_playing(cx, a->pulse) ? "Pause" : "Play", play, a),
        veka_frame(heart, 44, 44),
        veka_font(veka_text(text), VEKA_FONT_FOOTNOTE),
    };
    return veka_hstack(12, rows, 3);
}

static void setup(VekaContext *cx, void *user) {
    Anima *a = user;
    a->open = veka_state_new_bool(cx, false);
    a->next_id = veka_state_new_int(cx, 4);
    a->count = veka_state_new_int(cx, 3);
    a->right = veka_state_new_bool(cx, false);
    a->pulse = veka_state_new_timeline(cx, a->template, true);
}

static VekaElement *body(VekaContext *cx, void *user) {
    Anima *a = user;
    VekaElement *left[] = {
        veka_font(veka_text("Anima in C"), VEKA_FONT_LARGE_TITLE),
        card(cx, a),
        geometry(cx, a),
        pulse(cx, a),
    };
    VekaElement *columns[] = {veka_vstack(24, left, 4), list(a)};
    VekaElement *content = veka_padding(veka_hstack(32, columns, 2), 24);
    VekaElement *background = veka_fill_paint(veka_rectangle(), veka_token("WindowBackground", VEKA_HIERARCHY_PRIMARY));
    VekaElement *layers[] = {background, content};
    return veka_zstack(layers, 2);
}

int main(void) {
    Anima a = {0};
    a.ids[0] = 1;
    a.ids[1] = 2;
    a.ids[2] = 3;
    a.nids = 3;

    a.template = veka_timeline_new();
    veka_timeline_key(a.template, "scale", 0.0f, 1.0f, VEKA_CURVE_EASE_OUT);
    veka_timeline_key(a.template, "scale", 0.15f, 1.35f, VEKA_CURVE_EASE_IN_OUT);
    veka_timeline_key(a.template, "scale", 0.5f, 1.0f, VEKA_CURVE_LINEAR);
    veka_timeline_key(a.template, "opacity", 0.0f, 0.6f, VEKA_CURVE_EASE_OUT);
    veka_timeline_key(a.template, "opacity", 0.15f, 1.0f, VEKA_CURVE_EASE_IN_OUT);
    veka_timeline_key(a.template, "opacity", 0.9f, 0.6f, VEKA_CURVE_LINEAR);
    veka_timeline_event(a.template, 0.15f, "beat");
    veka_timeline_length(a.template, 0.9f);
    veka_timeline_looping(a.template, true);

    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Anima in C", 820, 560, setup, body, &a);
    int code = veka_app_run(app);
    veka_timeline_free(a.template);
    if (code != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
