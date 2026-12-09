/*
 * The "editor" example of the `veka/dock` plugin, in C: the plugin loaded with `veka_plugin_load`, its
 * `dock.Space` and `dock.Panel` built with `veka_plugin_view`, the layout in a text state. Same editor as
 * crates/veka-ffi/examples/dock_editor.rs (Rust) and dock_editor.vk (.vk).
 *
 * Drag a tab onto a side or the middle of a zone, double-click a tab to put its panel in its own window
 * (double-click that window's bar to dock it back), close a panel with ×. The layout is saved in
 * `dock_editor_layout.txt` and restored at the next launch.
 *
 * Build and run: see examples/c/CMakeLists.txt (it also builds the plugin and makes its package).
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "veka.h"

#define LAYOUT_FILE "dock_editor_layout.txt"
#define MAX_HIDDEN 8

static const char *DEFAULT_LAYOUT =
    "veka-dock 1\n"
    "split horizontal\n"
    "  0.22 tabs scene* assets\n"
    "  0.56 split vertical\n"
    "    0.72 tabs viewport*\n"
    "    0.28 tabs console*\n"
    "  0.22 tabs inspector*\n";

typedef struct {
    VekaState *layout;
    char *saved;          /* the layout last written to the file */
    char *initial;        /* the layout read from the file at launch */
    char hidden[MAX_HIDDEN][32]; /* the closed panels, for the "Show" buttons */
    size_t hidden_count;
} Editor;

typedef struct {
    Editor *editor;
    size_t index;
} ShowButton;

static ShowButton show_buttons[MAX_HIDDEN];

static char *read_file(const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) {
        return NULL;
    }
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    fseek(f, 0, SEEK_SET);
    char *text = malloc((size_t)n + 1);
    size_t got = fread(text, 1, (size_t)n, f);
    text[got] = '\0';
    fclose(f);
    return text;
}

static void write_file(const char *path, const char *text) {
    FILE *f = fopen(path, "wb");
    if (f) {
        fputs(text, f);
        fclose(f);
    }
}

/* The ids of the `hidden …` line of the layout. */
static void read_hidden(Editor *e, const char *layout) {
    e->hidden_count = 0;
    const char *line = strstr(layout, "\nhidden ");
    if (!line) {
        return;
    }
    line += strlen("\nhidden ");
    while (*line && *line != '\n' && e->hidden_count < MAX_HIDDEN) {
        size_t n = strcspn(line, " \n");
        if (n > 0 && n < sizeof e->hidden[0]) {
            memcpy(e->hidden[e->hidden_count], line, n);
            e->hidden[e->hidden_count][n] = '\0';
            e->hidden_count++;
        }
        line += n;
        while (*line == ' ') {
            line++;
        }
    }
}

/* Shows a closed panel again: the layout without it in its `hidden` line (the Space puts it back in the
 * first zone, like `dock.show` in `.vk`). */
static void show_panel(VekaContext *cx, void *user) {
    ShowButton *b = user;
    Editor *e = b->editor;
    const char *id = e->hidden[b->index];
    const char *layout = veka_state_get_string(cx, e->layout);
    size_t size = strlen(layout) + 1;
    char *out = malloc(size);
    out[0] = '\0';
    const char *line = layout;
    while (*line) {
        size_t n = strcspn(line, "\n");
        if (strncmp(line, "hidden ", 7) == 0) {
            /* The same line without `id`, or no line when it was the only one. */
            char kept[256] = "hidden";
            const char *word = line + 7;
            const char *end = line + n;
            int any = 0;
            while (word < end) {
                size_t w = strcspn(word, " \n");
                if (w > 0 && !(w == strlen(id) && strncmp(word, id, w) == 0) &&
                    strlen(kept) + w + 2 < sizeof kept) {
                    strcat(kept, " ");
                    strncat(kept, word, w);
                    any = 1;
                }
                word += w;
                while (word < end && *word == ' ') {
                    word++;
                }
            }
            if (any) {
                strcat(out, kept);
                strcat(out, "\n");
            }
        } else {
            strncat(out, line, n);
            strcat(out, "\n");
        }
        line += n;
        if (*line == '\n') {
            line++;
        }
    }
    veka_state_set_string(cx, e->layout, out);
    free(out);
}

static void reset_layout(VekaContext *cx, void *user) {
    Editor *e = user;
    veka_state_set_string(cx, e->layout, DEFAULT_LAYOUT);
}

static void setup(VekaContext *cx, void *user) {
    Editor *e = user;
    e->layout = veka_state_new_string(cx, e->initial ? e->initial : DEFAULT_LAYOUT);
}

static VekaElement *panel(const char *id, const char *title, int closable, VekaElement *content) {
    VekaParam params[] = {
        {"id", veka_string(id)},
        {"title", veka_string(title)},
        {"closable", veka_bool(closable)},
    };
    VekaElement *p = veka_plugin_view("dock.Panel", params, 3, &content, 1);
    return p ? p : veka_text(veka_last_error());
}

static VekaElement *lines(const char *const *texts, size_t count) {
    VekaElement *items[8];
    size_t n = 0;
    for (size_t i = 0; i < count && n < 7; i++) {
        items[n++] = veka_text(texts[i]);
    }
    items[n++] = veka_spacer();
    return veka_padding(veka_vstack_aligned(4, VEKA_ALIGNMENT_LEADING, items, n), 8);
}

static VekaElement *body(VekaContext *cx, void *user) {
    Editor *e = user;
    const char *layout = veka_state_get_string(cx, e->layout);
    /* The layout changed (a drag, a close, a window moved…): saved for the next launch. */
    if (!e->saved || strcmp(e->saved, layout) != 0) {
        write_file(LAYOUT_FILE, layout);
        free(e->saved);
        e->saved = malloc(strlen(layout) + 1);
        strcpy(e->saved, layout);
    }
    read_hidden(e, layout);

    VekaElement *toolbar[MAX_HIDDEN + 3];
    size_t t = 0;
    toolbar[t++] = veka_font(veka_text("Editor"), VEKA_FONT_HEADLINE);
    toolbar[t++] = veka_spacer();
    for (size_t i = 0; i < e->hidden_count; i++) {
        char title[48];
        snprintf(title, sizeof title, "Show %s", e->hidden[i]);
        show_buttons[i].editor = e;
        show_buttons[i].index = i;
        toolbar[t++] = veka_button(title, show_panel, &show_buttons[i]);
    }
    toolbar[t++] = veka_button("Reset layout", reset_layout, e);

    static const char *const scene[] = {"World", "  Camera", "  Light", "  Player"};
    static const char *const inspector[] = {"Player", "Position  0, 0, 0", "Speed  4.5"};
    VekaElement *panels[] = {
        panel("scene", "Scene", 1, lines(scene, 4)),
        panel("assets", "Assets", 1, veka_padding(veka_text("textures/  models/  sounds/"), 8)),
        panel("viewport", "Viewport", 0, veka_fill(veka_rectangle(), veka_hex(0x1F242E))),
        panel("console", "Console", 1, veka_padding(veka_font(veka_text("Ready."), VEKA_FONT_CAPTION), 8)),
        panel("inspector", "Inspector", 1, lines(inspector, 3)),
    };
    VekaParam params[] = {{"layout", veka_state_value(e->layout, VEKA_STATE_KIND_STRING)}};
    VekaElement *space = veka_plugin_view("dock.Space", params, 1, panels, 5);
    if (!space) {
        space = veka_text(veka_last_error());
    }
    VekaElement *rows[] = {veka_padding(veka_hstack(8, toolbar, t), 8), space};
    return veka_vstack(0, rows, 2);
}

int main(int argc, char **argv) {
    /* The folder of the plugin's package: the argument, or the one CMake made. */
    const char *package = argc > 1 ? argv[1] : VEKA_DOCK_PACKAGE;
    if (veka_plugin_load(package) != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    Editor e = {0};
    e.initial = read_file(LAYOUT_FILE);
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Editor", 1100, 700, setup, body, &e);
    int status = veka_app_run(app);
    if (status != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
    }
    free(e.initial);
    free(e.saved);
    return status != 0;
}
