/*
 * Un inspecteur d'objet, en C (étape 14) : un menu avec sections, sous-menu et raccourcis ; un clic droit
 * pour copier ou coller le nom ; la couleur avec ses composantes dans la ligne ; un raccourci à
 * enregistrer ; la courbe des images avec l'infobulle du point survolé ; un objet à glisser sur une pièce,
 * avec l'étiquette du dépôt près du curseur. Comme crates/veka/examples/inspecteur.rs.
 *
 * Construire et lancer : voir examples/c/CMakeLists.txt.
 */
#include <stdio.h>
#include <string.h>

#include "veka.h"

typedef struct {
    VekaState *nom;
    VekaState *couleur;
    VekaState *raccourci;
    VekaState *survol;
    VekaState *attache;
    VekaState *dernier;
    VekaState *grille;
} Inspecteur;

static const float IMAGES[] = {16.4f, 16.9f, 17.1f, 33.2f, 16.6f, 16.8f, 18.0f, 16.5f};

/* Les états de la vue, toujours déclarés dans le même ordre. */
static void setup(VekaContext *cx, void *user) {
    Inspecteur *s = user;
    s->nom = veka_state_new_string(cx, "Lampe");
    s->couleur = veka_state_new_color(cx, veka_rgb(1.0f, 0.8f, 0.3f));
    s->raccourci = veka_state_new_string(cx, "ctrl+l");
    s->survol = veka_state_new_int(cx, -1);
    s->attache = veka_state_new_string(cx, "Rien d'attaché");
    s->dernier = veka_state_new_string(cx, "Aucune action");
    s->grille = veka_state_new_bool(cx, true);
}

static void lampe(VekaContext *cx, void *user) {
    veka_state_set_string(cx, ((Inspecteur *)user)->nom, "Lampe");
}

static void camera(VekaContext *cx, void *user) {
    veka_state_set_string(cx, ((Inspecteur *)user)->nom, "Caméra");
}

static void rouge(VekaContext *cx, void *user) {
    veka_state_set_color(cx, ((Inspecteur *)user)->couleur, veka_rgb(1.0f, 0.25f, 0.2f));
}

static void bleu(VekaContext *cx, void *user) {
    veka_state_set_color(cx, ((Inspecteur *)user)->couleur, veka_rgb(0.2f, 0.45f, 1.0f));
}

static void dupliquer(VekaContext *cx, void *user) {
    Inspecteur *s = user;
    char texte[128];
    snprintf(texte, sizeof texte, "Dupliquer %s", veka_state_get_string(cx, s->nom));
    veka_state_set_string(cx, s->dernier, texte);
}

static void copier(VekaContext *cx, void *user) {
    veka_clipboard_set_text(veka_state_get_string(cx, ((Inspecteur *)user)->nom));
}

static void coller(VekaContext *cx, void *user) {
    veka_state_set_string(cx, ((Inspecteur *)user)->nom, veka_clipboard_text());
}

/* Le nom de l'objet glissé (ses octets ne finissent pas par un zéro). */
static void nom_de(const VekaDragItem *items, size_t count, char *out, size_t size) {
    size_t n = count > 0 ? items[0].len : 0;
    if (n >= size) {
        n = size - 1;
    }
    if (n > 0) {
        memcpy(out, items[0].data, n);
    }
    out[n] = '\0';
}

static void depose(VekaContext *cx, const VekaDragItem *items, size_t count, float x, float y, void *user) {
    (void)x;
    (void)y;
    char nom[64], texte[128];
    nom_de(items, count, nom, sizeof nom);
    snprintf(texte, sizeof texte, "%s attaché à Pièce", nom);
    veka_state_set_string(cx, ((Inspecteur *)user)->attache, texte);
}

static void refuse(VekaContext *cx, const VekaDragItem *items, size_t count, float x, float y, void *user) {
    (void)items;
    (void)count;
    (void)x;
    (void)y;
    veka_state_set_string(cx, ((Inspecteur *)user)->attache, "?");
}

static const char *etiquette(const VekaDragItem *items, size_t count, float x, float y, bool *refused,
                             void *user) {
    (void)x;
    (void)y;
    (void)refused;
    (void)user;
    static char texte[128];
    char nom[64];
    nom_de(items, count, nom, sizeof nom);
    snprintf(texte, sizeof texte, "Attacher %s à Pièce", nom);
    return texte;
}

static const char *verrouille(const VekaDragItem *items, size_t count, float x, float y, bool *refused,
                              void *user) {
    (void)items;
    (void)count;
    (void)x;
    (void)y;
    (void)user;
    *refused = true;
    return "Ce groupe est verrouillé";
}

static VekaElement *body(VekaContext *cx, void *user) {
    Inspecteur *s = user;
    static const char *const OBJET[] = {"objet"};

    VekaElement *creer[] = {veka_button("Lampe", lampe, s), veka_button("Caméra", camera, s)};
    VekaElement *couleurs[] = {veka_button("Rouge", rouge, s), veka_button("Bleu", bleu, s)};
    VekaElement *lignes[] = {
        veka_section("Créer", NULL, creer, 2),
        veka_menu("Couleur", couleurs, 2),
        veka_toggle("Grille", s->grille),
        veka_divider(),
        veka_keyboard_shortcut(veka_button("Dupliquer", dupliquer, s), "d", VEKA_MODIFIER_COMMAND),
    };
    VekaElement *haut[] = {
        veka_menu("Objet", lignes, sizeof lignes / sizeof lignes[0]),
        veka_spacer(),
        veka_font(veka_text(veka_state_get_string(cx, s->dernier)), VEKA_FONT_FOOTNOTE),
    };

    VekaElement *menu_nom[] = {veka_button("Copier le nom", copier, s), veka_button("Coller le nom", coller, s)};
    VekaElement *raccourci[] = {veka_text("Raccourci"), veka_spacer(), veka_shortcut_recorder(s->raccourci)};

    VekaChartSeries serie = {IMAGES, sizeof IMAGES / sizeof IMAGES[0], veka_rgb(0.0f, 0.48f, 1.0f)};
    VekaChartStyle style = veka_chart_style();
    style.area = true;
    style.has_rule = true;
    style.rule = 16.7f;
    style.grid = veka_state_get_bool(cx, s->grille) ? 4 : 0;
    int64_t survol = veka_state_get_int(cx, s->survol);
    char aide[32];
    if (survol < 0) {
        snprintf(aide, sizeof aide, "Survolez la courbe");
    } else {
        snprintf(aide, sizeof aide, "Image %lld", (long long)survol);
    }

    const char *nom = veka_state_get_string(cx, s->nom);
    VekaColor fond = veka_rgb(0.9f, 0.9f, 0.92f);
    VekaElement *objet = veka_draggable(veka_background(veka_padding(veka_text(nom), 10), fond), "objet",
                                        (const uint8_t *)nom, strlen(nom));
    VekaElement *piece = veka_drop_destination(veka_background(veka_frame(veka_text("Pièce"), 110, 44), fond),
                                               OBJET, 1, depose, NULL, s);
    VekaElement *verrou = veka_drop_destination(
        veka_background(veka_frame(veka_text("Verrouillé"), 110, 44), fond), OBJET, 1, refuse, NULL, s);
    VekaElement *glisser[] = {objet, veka_drop_hint(piece, etiquette, s), veka_drop_hint(verrou, verrouille, s)};

    VekaElement *vue[] = {
        veka_hstack(8, haut, 3),
        veka_context_menu(veka_text_field("Nom", s->nom), menu_nom, 2),
        veka_color_picker_inline("Couleur", s->couleur, true, VEKA_CHANNEL_RANGE_BYTE),
        veka_hstack(8, raccourci, 3),
        veka_frame(veka_chart_ex(&serie, 1, &style, s->survol, true), -1, 90),
        veka_font(veka_text(aide), VEKA_FONT_FOOTNOTE),
        veka_hstack(16, glisser, 3),
        veka_text(veka_state_get_string(cx, s->attache)),
    };
    return veka_padding(veka_vstack_aligned(12, VEKA_ALIGNMENT_LEADING, vue, sizeof vue / sizeof vue[0]), 20);
}

int main(void) {
    Inspecteur s = {0};
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Inspecteur", 560, 640, setup, body, &s);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka : %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
