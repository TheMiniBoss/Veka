/*
 * The example of step 9, in C: name, email and password. Tab goes from one field to the next, Enter submits
 * and Escape clears. The same view as crates/veka/examples/sign_up_form.rs.
 *
 * Build and run: see examples/c/CMakeLists.txt.
 */
#include <stdio.h>
#include <string.h>

#include "veka.h"

typedef struct {
    VekaState *name;
    VekaState *email;
    VekaState *password;
    VekaState *message;
} SignUpForm;

static void submit(VekaContext *cx, void *user) {
    SignUpForm *f = user;
    char name[256], email[256], text[600];
    /* `veka_state_get_string` keeps its text only until the next call: copy it. */
    snprintf(name, sizeof name, "%s", veka_state_get_string(cx, f->name));
    snprintf(email, sizeof email, "%s", veka_state_get_string(cx, f->email));
    if (name[0] == '\0') {
        veka_state_set_string(cx, f->message, "The name is missing.");
    } else {
        snprintf(text, sizeof text, "Welcome, %s (%s)!", name, email);
        veka_state_set_string(cx, f->message, text);
    }
}

static void clear(VekaContext *cx, void *user) {
    SignUpForm *f = user;
    veka_state_set_string(cx, f->name, "");
    veka_state_set_string(cx, f->email, "");
    veka_state_set_string(cx, f->password, "");
    veka_state_set_string(cx, f->message, "Form cleared.");
}

/* The states of the view, always declared in the same order. */
static void setup(VekaContext *cx, void *user) {
    SignUpForm *f = user;
    f->name = veka_state_new_string(cx, "");
    f->email = veka_state_new_string(cx, "");
    f->password = veka_state_new_string(cx, "");
    f->message = veka_state_new_string(cx, "Fill in the form, then press Enter.");
}

static VekaElement *body(VekaContext *cx, void *user) {
    SignUpForm *f = user;
    VekaElement *buttons[] = {
        veka_keyboard_shortcut(veka_button("Clear", clear, f), "escape", 0),
        veka_button("Submit", submit, f),
    };
    VekaElement *rows[] = {
        veka_font(veka_text("Sign up"), VEKA_FONT_TITLE),
        veka_text("Name"),
        veka_frame(veka_text_field("Ana Martin", f->name), 280, -1),
        veka_text("Email"),
        veka_frame(veka_text_field("ana@example.com", f->email), 280, -1),
        veka_text("Password"),
        veka_frame(veka_secure_field("At least 8 characters", f->password), 280, -1),
        veka_font(veka_text(veka_state_get_string(cx, f->message)), VEKA_FONT_HEADLINE),
        veka_hstack(12, buttons, 2),
        veka_font(veka_text("Tab: next field · Enter: submit · Escape: clear"), VEKA_FONT_CAPTION),
    };
    /* A stack aligned on the left, through the direct access to the schema. */
    VekaParam pile[] = {
        {"alignment", veka_enum("leading")},
        {"spacing", veka_number(12)},
    };
    VekaElement *view = veka_element("VStack", pile, 2, rows, sizeof rows / sizeof rows[0]);
    return veka_padding(veka_on_submit(view, submit, f), 24);
}

int main(void) {
    SignUpForm f = {0};
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Form", 420, 520, setup, body, &f);
    if (veka_app_run(app) != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    return 0;
}
