/*
 * `List` (step 11), in C: 100,000 contacts sorted by letter, a search, the selection (click, arrows) and
 * Delete to erase. `veka_for_each` calls `contact` only for the rows that are about to show.
 * As crates/veka/examples/contacts.rs (in C, the selection is a single row: an integer state).
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <ctype.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#include "veka.h"

/* 100 names × 100 first names × 10 cities: contact `i` has the name `i / 1000`, the first name
 * `i / 10 % 100` and the city `i % 10`. Names and first names are in alphabetical order. */
static const char *const NAMES[100] = {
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
static const char *const FIRST_NAMES[100] = {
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
static const char *const CITIES[10] = {
    "Bordeaux", "Brest", "Lille", "Lyon", "Marseille", "Nantes", "Nice", "Paris", "Rennes", "Toulouse",
};
static const char *const LETTERS[26] = {
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M",
    "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
};

#define CONTACTS 100000

/* The contacts left of a name, computed again each time the view is built. */
typedef struct {
    size_t count;
    int ids[1000];
} Remaining;

typedef struct {
    VekaState *query;
    VekaState *choice;
    /* Changes at each deletion: the view is built again. */
    VekaState *version;
    bool erased[CONTACTS];
    Remaining remaining[100];
} Contacts;

/* `text` contains `pattern`, whatever the case (ASCII). */
static bool contains_text(const char *text, const char *pattern) {
    size_t n = strlen(pattern);
    for (const char *t = text; *t; t++) {
        size_t k = 0;
        while (k < n && t[k] && tolower((unsigned char)t[k]) == tolower((unsigned char)pattern[k])) {
            k++;
        }
        if (k == n) {
            return true;
        }
    }
    return n == 0;
}

/* Called by Veka for each row that is about to show. */
static VekaElement *contact(VekaContext *cx, size_t k, void *user) {
    (void)cx;
    const Remaining *r = user;
    int i = r->ids[k];
    char name[64];
    snprintf(name, sizeof name, "%s %s", FIRST_NAMES[i / 10 % 100], NAMES[i / 1000]);
    VekaElement *texts[] = {
        veka_text(name),
        veka_font(veka_text(CITIES[i % 10]), VEKA_FONT_CAPTION),
    };
    return veka_id(veka_vstack_aligned(2, VEKA_ALIGNMENT_LEADING, texts, 2), i);
}

/* Delete: the selected rows are erased. */
static void clear(VekaContext *cx, const int64_t *ids, size_t count, void *user) {
    Contacts *c = user;
    for (size_t k = 0; k < count; k++) {
        if (ids[k] >= 0 && ids[k] < CONTACTS) {
            c->erased[ids[k]] = true;
        }
    }
    veka_state_set_int(cx, c->version, veka_state_get_int(cx, c->version) + 1);
}

/* The states of the view, always declared in the same order. */
static void setup(VekaContext *cx, void *user) {
    Contacts *c = user;
    c->query = veka_state_new_string(cx, "");
    c->choice = veka_state_new_int(cx, -1);
    c->version = veka_state_new_int(cx, 0);
}

static VekaElement *body(VekaContext *cx, void *user) {
    Contacts *c = user;
    (void)veka_state_get_int(cx, c->version);
    char q[128];
    snprintf(q, sizeof q, "%s", veka_state_get_string(cx, c->query));

    /* The names that match the search, and the contacts they have left. */
    bool shown[100];
    size_t total = 0;
    for (int n = 0; n < 100; n++) {
        shown[n] = contains_text(NAMES[n], q);
        Remaining *r = &c->remaining[n];
        r->count = 0;
        if (shown[n]) {
            for (int i = n * 1000; i < n * 1000 + 1000; i++) {
                if (!c->erased[i]) {
                    r->ids[r->count++] = i;
                }
            }
            total += r->count;
        }
    }

    /* One section per letter, with the names that start with it. */
    VekaElement *sections[26];
    size_t nsections = 0;
    for (int l = 0; l < 26; l++) {
        VekaElement *rows[100];
        size_t nrows = 0;
        for (int n = 0; n < 100; n++) {
            if (shown[n] && NAMES[n][0] == LETTERS[l][0]) {
                rows[nrows++] = veka_for_each(c->remaining[n].count, contact, &c->remaining[n]);
            }
        }
        if (nrows > 0) {
            sections[nsections++] = veka_section(LETTERS[l], NULL, rows, nrows);
        }
    }

    char footer[160];
    int64_t chosen = veka_state_get_int(cx, c->choice);
    if (chosen >= 0 && chosen < CONTACTS) {
        snprintf(footer, sizeof footer, "%zu contacts, selected: %s %s", total, FIRST_NAMES[chosen / 10 % 100],
                 NAMES[chosen / 1000]);
    } else {
        snprintf(footer, sizeof footer, "%zu contacts", total);
    }
    VekaElement *view[] = {
        veka_font(veka_text("Contacts"), VEKA_FONT_TITLE),
        veka_text_field("Search a name", c->query),
        veka_on_delete(veka_list(c->choice, sections, nsections), clear, c),
        veka_font(veka_text(footer), VEKA_FONT_CAPTION),
    };
    return veka_padding(veka_vstack(12, view, 4), 24);
}

int main(void) {
    static Contacts c;
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Contacts", 420, 640, setup, body, &c);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
