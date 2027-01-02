/* The .vk language from C: the view comes from `shop.vk`, the items from C, and the purchases come back to
 * C. In debug, the file is read again as soon as it changes.
 *
 *   cmake -S examples/c -B build/c && cmake --build build/c && build/c/shop
 */
#include <stdio.h>

#include "veka.h"

#ifndef VEKA_VK_DIR
#define VEKA_VK_DIR "."
#endif

static VekaData *item(const char *name, int64_t price, bool fresh) {
    VekaData *a = veka_data_record();
    veka_data_set(a, "name", veka_data_string(name));
    veka_data_set(a, "price", veka_data_int(price));
    veka_data_set(a, "fresh", veka_data_bool(fresh));
    return a;
}

static void purchase(const char *view, const char *event, const VekaData *value, void *user) {
    char name[64];
    int *purchases = (int *)user;
    veka_data_text(value, name, sizeof name);
    *purchases += 1;
    printf("%s.%s: %s (purchase %d)\n", view, event, name, *purchases);
    fflush(stdout);
}

int main(void) {
    static int purchases = 0;
    VekaApp *app = veka_app_new();
    VekaWindowDesc desc = veka_window_desc_default("Shop (.vk from C)");
    desc.width = 520.0f;
    desc.height = 360.0f;
    VekaVk *vk = veka_app_add_window_vk(app, &desc, VEKA_VK_DIR "/shop.vk", "Shop");
    if (vk == NULL) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
        veka_app_free(app);
        return 1;
    }

    VekaData *items = veka_data_array();
    veka_data_push(items, item("Sword", 12, false));
    veka_data_push(items, item("Shield", 8, true));
    veka_data_push(items, item("Potion", 3, false));
    VekaData *model = veka_data_record();
    veka_data_set(model, "items", items);
    veka_vk_set_model(vk, model);
    veka_vk_on_event(vk, purchase, &purchases);

    int code = veka_app_run(app);
    if (code != 0) {
        fprintf(stderr, "Veka: %s\n", veka_last_error());
    }
    veka_vk_free(vk);
    return code;
}
