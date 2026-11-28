/*
 * `List` (étape 11), en C : 100 000 contacts rangés par lettre, une recherche, la sélection (clic, flèches)
 * et Suppr pour effacer. `veka_for_each` rappelle `contact` seulement pour les lignes qui vont se voir.
 * Comme crates/veka/examples/contacts.rs (en C, la sélection est d'une seule ligne : un état entier).
 *
 * Construire et lancer : voir examples/c/CMakeLists.txt.
 */
#include <ctype.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#include "veka.h"

/* 100 noms × 100 prénoms × 10 villes : le contact `i` a le nom `i / 1000`, le prénom `i / 10 % 100` et la
 * ville `i % 10`. Les noms et les prénoms sont dans l'ordre alphabétique. */
static const char *const NOMS[100] = {
    "Adam", "Aubert", "Bailly", "Barbier", "Baron", "Bernard", "Bertin", "Blanc",
    "Bonnet", "Boucher", "Bourgeois", "Boyer", "Brun", "Caron", "Carpentier", "Chevalier",
    "Clément", "Colin", "Collet", "Cordier", "Dubois", "Dufour", "Dumas", "Dupont",
    "Durand", "Fabre", "Faure", "Fleury", "Fontaine", "Fournier", "François", "Garnier",
    "Gauthier", "Gérard", "Girard", "Guérin", "Guillaume", "Hamon", "Henry", "Hoarau",
    "Hubert", "Huet", "Ibanez", "Jacob", "Joly", "Julien", "Klein", "Lacroix",
    "Lambert", "Laurent", "Leblanc", "Leclerc", "Lefèvre", "Legrand", "Lemaire", "Leroy",
    "Lucas", "Marchand", "Martin", "Masson", "Mathieu", "Mercier", "Meyer", "Michel",
    "Moreau", "Morel", "Muller", "Nicolas", "Noël", "Olivier", "Paris", "Perrin",
    "Petit", "Picard", "Pierre", "Quentin", "Renard", "Renaud", "Rey", "Richard",
    "Robert", "Robin", "Roche", "Roger", "Rolland", "Rousseau", "Roussel", "Roux",
    "Roy", "Schmitt", "Simon", "Thomas", "Uzan", "Vasseur", "Vidal", "Vincent",
    "Weber", "Xavier", "Yildiz", "Zimmermann",
};
static const char *const PRENOMS[100] = {
    "Adèle", "Agathe", "Alice", "Ambre", "Amélie", "Anna", "Antoine", "Arthur",
    "Axel", "Baptiste", "Basile", "Bastien", "Benjamin", "Camille", "Capucine", "Céline",
    "Charles", "Chloé", "Clara", "Clément", "Damien", "Daniel", "David", "Diane",
    "Élise", "Élodie", "Elsa", "Emma", "Enzo", "Étienne", "Eva", "Fanny",
    "Félix", "Florence", "Gabriel", "Gaspard", "Hélène", "Hugo", "Inès", "Isaac",
    "Jade", "Jeanne", "Jules", "Julia", "Juliette", "Justine", "Léa", "Léna",
    "Léo", "Léon", "Lina", "Lise", "Lou", "Louis", "Louise", "Luc",
    "Lucas", "Lucie", "Manon", "Marc", "Margaux", "Margot", "Marie", "Martin",
    "Mathis", "Maxime", "Mia", "Mila", "Nathan", "Nina", "Noah", "Noé",
    "Noémie", "Nora", "Olivia", "Oscar", "Paul", "Pauline", "Pierre", "Quentin",
    "Raphaël", "Romain", "Romane", "Rose", "Sacha", "Salomé", "Samuel", "Sarah",
    "Simon", "Sofia", "Thomas", "Timéo", "Timothée", "Tom", "Valentin", "Victoire",
    "Victor", "Yanis", "Yasmine", "Zoé",
};
static const char *const VILLES[10] = {
    "Bordeaux", "Brest", "Lille", "Lyon", "Marseille", "Nantes", "Nice", "Paris", "Rennes", "Toulouse",
};
static const char *const LETTRES[26] = {
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M",
    "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
};

#define CONTACTS 100000

/* Les contacts d'un nom qui restent, recalculés à chaque fois que la vue est construite. */
typedef struct {
    size_t count;
    int ids[1000];
} Restants;

typedef struct {
    VekaState *recherche;
    VekaState *choix;
    /* Change à chaque suppression : la vue se reconstruit. */
    VekaState *version;
    bool efface[CONTACTS];
    Restants restants[100];
} Contacts;

/* `texte` contient `motif`, sans tenir compte des majuscules (ASCII). */
static bool contient(const char *texte, const char *motif) {
    size_t n = strlen(motif);
    for (const char *t = texte; *t; t++) {
        size_t k = 0;
        while (k < n && t[k] && tolower((unsigned char)t[k]) == tolower((unsigned char)motif[k])) {
            k++;
        }
        if (k == n) {
            return true;
        }
    }
    return n == 0;
}

/* Appelée par Veka pour chaque ligne qui va se voir. */
static VekaElement *contact(VekaContext *cx, size_t k, void *user) {
    (void)cx;
    const Restants *r = user;
    int i = r->ids[k];
    char nom[64];
    snprintf(nom, sizeof nom, "%s %s", PRENOMS[i / 10 % 100], NOMS[i / 1000]);
    VekaElement *textes[] = {
        veka_text(nom),
        veka_font(veka_text(VILLES[i % 10]), VEKA_FONT_CAPTION),
    };
    return veka_id(veka_vstack_aligned(2, VEKA_ALIGNMENT_LEADING, textes, 2), i);
}

/* Suppr : les lignes choisies sont effacées. */
static void effacer(VekaContext *cx, const int64_t *ids, size_t count, void *user) {
    Contacts *c = user;
    for (size_t k = 0; k < count; k++) {
        if (ids[k] >= 0 && ids[k] < CONTACTS) {
            c->efface[ids[k]] = true;
        }
    }
    veka_state_set_int(cx, c->version, veka_state_get_int(cx, c->version) + 1);
}

/* Les états de la vue, toujours déclarés dans le même ordre. */
static void setup(VekaContext *cx, void *user) {
    Contacts *c = user;
    c->recherche = veka_state_new_string(cx, "");
    c->choix = veka_state_new_int(cx, -1);
    c->version = veka_state_new_int(cx, 0);
}

static VekaElement *body(VekaContext *cx, void *user) {
    Contacts *c = user;
    (void)veka_state_get_int(cx, c->version);
    char q[128];
    snprintf(q, sizeof q, "%s", veka_state_get_string(cx, c->recherche));

    /* Les noms qui correspondent à la recherche, et leurs contacts qui restent. */
    bool montre[100];
    size_t total = 0;
    for (int n = 0; n < 100; n++) {
        montre[n] = contient(NOMS[n], q);
        Restants *r = &c->restants[n];
        r->count = 0;
        if (montre[n]) {
            for (int i = n * 1000; i < n * 1000 + 1000; i++) {
                if (!c->efface[i]) {
                    r->ids[r->count++] = i;
                }
            }
            total += r->count;
        }
    }

    /* Une section par lettre, avec les noms qui commencent par elle. */
    VekaElement *sections[26];
    size_t nsections = 0;
    for (int l = 0; l < 26; l++) {
        VekaElement *lignes[100];
        size_t nlignes = 0;
        for (int n = 0; n < 100; n++) {
            if (montre[n] && NOMS[n][0] == LETTRES[l][0]) {
                lignes[nlignes++] = veka_for_each(c->restants[n].count, contact, &c->restants[n]);
            }
        }
        if (nlignes > 0) {
            sections[nsections++] = veka_section(LETTRES[l], NULL, lignes, nlignes);
        }
    }

    char pied[160];
    int64_t choisi = veka_state_get_int(cx, c->choix);
    if (choisi >= 0 && choisi < CONTACTS) {
        snprintf(pied, sizeof pied, "%zu contacts, choisi : %s %s", total, PRENOMS[choisi / 10 % 100],
                 NOMS[choisi / 1000]);
    } else {
        snprintf(pied, sizeof pied, "%zu contacts", total);
    }
    VekaElement *vue[] = {
        veka_font(veka_text("Contacts"), VEKA_FONT_TITLE),
        veka_text_field("Rechercher un nom", c->recherche),
        veka_on_delete(veka_list(c->choix, sections, nsections), effacer, c),
        veka_font(veka_text(pied), VEKA_FONT_CAPTION),
    };
    return veka_padding(veka_vstack(12, vue, 4), 24);
}

int main(void) {
    static Contacts c;
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Contacts", 420, 640, setup, body, &c);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka : %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
