/*
 * Les contrôles, en C : un interrupteur, une glissière, un stepper, deux pickers (segmenté et en menu) et un
 * filet, qui règlent une forme en direct. Comme crates/veka/examples/controles.rs.
 *
 * Construire et lancer : voir examples/c/CMakeLists.txt.
 */
#include <stdio.h>

#include "veka.h"

typedef struct {
    VekaState *visible;
    VekaState *taille;
    VekaState *nombre;
    VekaState *forme;
    VekaState *couleur;
} Reglages;

static const char *const FORMES[] = {"Cercle", "Carré", "Capsule"};
static const char *const COULEURS[] = {"Bleu", "Vert", "Orange"};
static const char *const TEINTES[] = {"Blue", "Green", "Orange"};

/* Les états de la vue, toujours déclarés dans le même ordre. */
static void setup(VekaContext *cx, void *user) {
    Reglages *r = user;
    r->visible = veka_state_new_bool(cx, true);
    r->taille = veka_state_new_number(cx, 60);
    r->nombre = veka_state_new_int(cx, 3);
    r->forme = veka_state_new_int(cx, 0);
    r->couleur = veka_state_new_int(cx, 0);
}

static VekaElement *body(VekaContext *cx, void *user) {
    Reglages *r = user;
    float t = (float)veka_state_get_number(cx, r->taille);
    int64_t nombre = veka_state_get_int(cx, r->nombre);
    int64_t forme = veka_state_get_int(cx, r->forme);
    int64_t couleur = veka_state_get_int(cx, r->couleur);
    const char *teinte = TEINTES[couleur >= 0 && couleur < 3 ? couleur : 0];

    VekaElement *formes[5];
    size_t n = 0;
    if (veka_state_get_bool(cx, r->visible)) {
        for (int64_t i = 0; i < nombre && i < 5; i++) {
            VekaPaint *p = veka_token(teinte, VEKA_HIERARCHY_PRIMARY);
            if (forme == 1) {
                formes[n++] = veka_frame(veka_fill_paint(veka_rounded_rect(8), p), t, t);
            } else if (forme == 2) {
                formes[n++] = veka_frame(veka_fill_paint(veka_capsule(), p), t * 1.6f, t);
            } else {
                formes[n++] = veka_frame(veka_fill_paint(veka_circle(), p), t, t);
            }
        }
    }
    char titre[32];
    snprintf(titre, sizeof titre, "Nombre : %lld", (long long)nombre);
    VekaElement *taille[] = {veka_text("Taille"), veka_slider(r->taille, 20, 100, 5)};
    VekaElement *vue[] = {
        veka_font(veka_text("Contrôles"), VEKA_FONT_TITLE),
        veka_toggle("Afficher les formes", r->visible),
        veka_hstack(12, taille, 2),
        veka_stepper(titre, r->nombre, 1, 5, 1),
        veka_picker("Forme", r->forme, FORMES, 3, VEKA_PICKER_STYLE_SEGMENTED),
        veka_picker("Couleur", r->couleur, COULEURS, 3, VEKA_PICKER_STYLE_MENU),
        veka_divider(),
        veka_frame(veka_hstack(8, formes, n), -1, 110),
        veka_spacer(),
    };
    return veka_padding(veka_vstack(12, vue, sizeof vue / sizeof vue[0]), 24);
}

int main(void) {
    Reglages r = {0};
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Contrôles", 520, 520, setup, body, &r);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka : %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
