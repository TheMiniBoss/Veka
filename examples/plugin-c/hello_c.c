/*
 * An example Veka plugin in C: three `.vk` functions under the prefix `hello_c`.
 *
 *   Text(hello_c.greet("Ada"))          // "Hello from C, Ada!"
 *   Text("\(hello_c.add(2, 3.5))")      // 5.5
 *   Text("\(hello_c.range(3))")         // [0, 1, 2]
 */
#include <stdio.h>
#include <string.h>

#include "veka_plugin.h"

/* The table Veka gave: valid while the plugin is loaded. */
static const VekaPluginApi *veka;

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
    out->abi = VEKA_PLUGIN_ABI;
    out->user = NULL;
    out->shutdown = shutdown;
    return 0;
}
