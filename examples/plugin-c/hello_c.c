/*
 * An example Veka plugin in C: three `.vk` functions and a view under the prefix `hello_c`.
 *
 *   Text(hello_c.greet("Ada"))          // "Hello from C, Ada!"
 *   Text("\(hello_c.add(2, 3.5))")      // 5.5
 *   Text("\(hello_c.range(3))")         // [0, 1, 2]
 *   hello_c.Badge(label: "C", on: $on) { Text("inside") }   // a view: "C: off", the children, a button
 */
#include <stddef.h>
#include <stdio.h>
#include <string.h>

#include "veka_plugin.h"
#include "veka_api.h"

/* The table Veka gave: valid while the plugin is loaded. */
static const VekaPluginApi *veka;
/* The functions of veka.h, to build views (interface 1.1): `vk->text(…)` is `veka_text(…)`. */
static const VekaApi *vk;

/* greet(name: String) -> String */
static void greet(void *user, VekaPluginCall *call) {
    (void)user;
    const VekaPluginValue *name = veka->arg(call, 0);
    if (veka->arg_count(call) != 1 || veka->kind(call, name) != VEKA_PLUGIN_KIND_STRING) {
        veka->set_error(call, "greet(name): one text expected");
        return;
    }
    char text[256];
    int n = snprintf(text, sizeof text, "Hello from C, %s!", veka->get_string(call, name, NULL));
    if (n < 0) n = 0;
    if ((size_t)n >= sizeof text) n = sizeof text - 1;
    veka->set_result(call, veka->new_string(call, text, (size_t)n));
}

/* add(a: Number, b: Number) -> Number */
static void add(void *user, VekaPluginCall *call) {
    (void)user;
    double sum = 0;
    for (size_t i = 0; i < veka->arg_count(call); i++) {
        const VekaPluginValue *v = veka->arg(call, i);
        VekaPluginKind k = veka->kind(call, v);
        if (k != VEKA_PLUGIN_KIND_INT && k != VEKA_PLUGIN_KIND_NUMBER) {
            veka->set_error(call, "add(…): numbers expected");
            return;
        }
        sum += veka->get_number(call, v);
    }
    veka->set_result(call, veka->new_number(call, sum));
}

/* range(n: Int) -> [Int]: 0, 1, … n - 1 */
static void range(void *user, VekaPluginCall *call) {
    (void)user;
    int64_t n = veka->get_int(call, veka->arg(call, 0));
    VekaPluginValue *list = veka->new_list(call);
    for (int64_t i = 0; i < n && i < 1000; i++) {
        veka->list_push(call, list, veka->new_int(call, i));
    }
    veka->set_result(call, list);
}

/* The new value of the `$state`: the opposite of the current one. */
static void toggle(void *user, VekaPluginCall *call) {
    (void)user;
    veka->set_result(call, veka->new_bool(call, !veka->get_bool(call, veka->arg(call, 0))));
}

static void on_switch(VekaContext *cx, void *user) {
    (void)cx;
    veka->binding_update((VekaPluginBinding *)user, toggle, NULL);
}

/* Called when Veka no longer needs the button's action. */
static void release(void *user) {
    veka->binding_release((VekaPluginBinding *)user);
}

/* Badge(label: String, on: $Bool) { children }: "label: on|off", the children, a button that switches. */
static void badge(void *user, VekaPluginCall *call) {
    (void)user;
    const char *label = NULL;
    const VekaPluginValue *on = NULL;
    for (size_t i = 0; i < veka->arg_count(call); i++) {
        const char *l = veka->arg_label(call, i, NULL);
        if (l && strcmp(l, "label") == 0) label = veka->get_string(call, veka->arg(call, i), NULL);
        if (l && strcmp(l, "on") == 0) on = veka->arg(call, i);
    }
    if (!on || veka->kind(call, on) != VEKA_PLUGIN_KIND_BINDING) {
        veka->set_error(call, "Badge(on:): a `$state` expected");
        return;
    }
    char text[128];
    snprintf(text, sizeof text, "%s: %s", label ? label : "", veka->get_bool(call, on) ? "on" : "off");

    VekaElement *items[16];
    size_t count = 0;
    items[count++] = vk->text(text);
    for (size_t i = 0; i < veka->child_count(call); i++) {
        VekaElement *child = (VekaElement *)veka->take_child(call, i);
        if (count < 15) items[count++] = child;
        else vk->element_free(child);
    }
    /* The action keeps the `$state`, and releases it when Veka frees the action. */
    VekaPluginBinding *state = veka->binding_retain(call, on);
    VekaParam params[2] = {
        {"title", vk->string("Switch")},
        {"action", vk->action_owned(on_switch, state, release)},
    };
    items[count++] = vk->element("Button", params, 2, NULL, 0);
    veka->set_view(call, vk->vstack(4, items, count));
}

static void shutdown(void *user) {
    (void)user;
}

VEKA_PLUGIN_ENTRY {
    /* The same major interface (Veka already checked `abi` of plugin.vk before loading the library). */
    if (api_abi >> 16 != VEKA_PLUGIN_ABI_MAJOR) {
        return 1;
    }
    veka = api;
    VekaPluginHost *host = out->host;
    if (!veka->register_function(host, "greet", greet, NULL) ||
        !veka->register_function(host, "add", add, NULL) ||
        !veka->register_function(host, "range", range, NULL)) {
        veka->log(host, VEKA_PLUGIN_LOG_ERROR, "a function could not be registered");
        return 1;
    }
    /* Views need interface 1.1 (Veka 0.10): an older Veka has no `veka` in its table. */
    if ((api_abi & 0xffff) >= 1 && api->size >= offsetof(VekaPluginApi, binding_update) + sizeof(void *)) {
        vk = (const VekaApi *)veka->veka(host);
    }
    if (!vk) {
        veka->log(host, VEKA_PLUGIN_LOG_WARNING, "this Veka cannot build views: no hello_c.Badge");
    } else if (!veka->register_view(host, "Badge", badge, NULL)) {
        veka->log(host, VEKA_PLUGIN_LOG_ERROR, "the view Badge could not be registered");
        return 1;
    }
    out->abi = VEKA_PLUGIN_ABI;
    out->user = NULL;
    out->shutdown = shutdown;
    return 0;
}
