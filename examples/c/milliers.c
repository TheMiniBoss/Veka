/*
 * L'exemple de l'étape 11, en C : 100 000 lignes de hauteurs différentes dans une pile paresseuse.
 * `veka_for_each` rappelle `ligne` seulement pour les lignes qui vont se voir.
 * Comme crates/veka/examples/milliers.rs.
 *
 * Construire et lancer : voir examples/c/CMakeLists.txt.
 */
#include <stdio.h>

#include "veka.h"

#define LIGNES 100000

static void aller_en_haut(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_scroll_to(0, veka_unit_point(0.5f, 0.0f));
}

static void haut(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_smooth(), aller_en_haut, user);
}

static void milieu(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_scroll_to(50000, veka_unit_point(0.5f, 0.0f));
}

static void aller_en_bas(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_scroll_to(LIGNES - 1, veka_unit_point(0.5f, 1.0f));
}

static void bas(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_smooth(), aller_en_bas, user);
}

/* Appelée par Veka pour chaque ligne qui va se voir. */
static VekaElement *ligne(VekaContext *cx, size_t i, void *user) {
    (void)cx;
    (void)user;
    char titre[32];
    snprintf(titre, sizeof titre, "Ligne %zu", i);
    VekaElement *textes[2];
    size_t n = 0;
    textes[n++] = veka_text(titre);
    /* Une ligne sur trois est plus haute. */
    if (i % 3 == 0) {
        textes[n++] = veka_font(veka_text("Une ligne plus haute"), VEKA_FONT_CAPTION);
    }
    VekaElement *morceaux[] = {
        veka_frame(veka_fill_paint(veka_circle(), veka_token("Blue", VEKA_HIERARCHY_PRIMARY)), 20, 20),
        veka_vstack_aligned(2, VEKA_ALIGNMENT_LEADING, textes, n),
        veka_spacer(),
    };
    return veka_id(veka_padding(veka_hstack(12, morceaux, 3), 8), (int64_t)i);
}

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    VekaElement *boutons[] = {
        veka_button("Haut", haut, user),
        veka_button("Ligne 50 000", milieu, user),
        veka_button("Bas", bas, user),
    };
    VekaElement *lignes[] = {veka_for_each(LIGNES, ligne, NULL)};
    VekaElement *vue[] = {
        veka_font(veka_text("100 000 lignes"), VEKA_FONT_TITLE),
        veka_hstack(12, boutons, 3),
        veka_scroll_view(VEKA_SCROLL_VERTICAL, veka_lazy_vstack(0, lignes, 1)),
        veka_font(veka_text("Seules les lignes proches de la vue existent"), VEKA_FONT_CAPTION),
    };
    return veka_padding(veka_vstack(12, vue, 4), 24);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Milliers", 480, 640, NULL, body, NULL);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka : %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
