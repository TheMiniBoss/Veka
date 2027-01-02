// Veka inside an SFML 3 window, on SFML's own OpenGL context (host mode, step 12).
//
// The "game" is SFML's: a field where a click drops a ball. Veka draws a panel on the left (a button, a
// counter, a minimap that shows the game's own texture without copy) over the game, and leaves the rest of
// the window to the game: clicks there are not taken by Veka.
//
// Build and run: see CMakeLists.txt in this folder. macOS: SFML's OpenGL is not available to Veka, so this
// example uses the pixel fallback there.
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <vector>

#include "veka_sfml.hpp"

namespace {

struct Game {
    sf::RenderTexture scene;
    std::vector<sf::Vector2f> balls;
    sf::Color color = sf::Color(255, 170, 40);
    VekaTexture *minimap = nullptr;  // the scene's texture, shown by Veka
    VekaState *clicks = nullptr;
};

void change_color(VekaContext *cx, void *user) {
    auto *g = static_cast<Game *>(user);
    g->color = g->color == sf::Color(255, 170, 40) ? sf::Color(90, 200, 255) : sf::Color(255, 170, 40);
    veka_state_set_int(cx, g->clicks, veka_state_get_int(cx, g->clicks) + 1);
}

void clear_balls(VekaContext *, void *user) { static_cast<Game *>(user)->balls.clear(); }

void setup(VekaContext *cx, void *user) { static_cast<Game *>(user)->clicks = veka_state_new_int(cx, 0); }

VekaElement *body(VekaContext *cx, void *user) {
    auto *g = static_cast<Game *>(user);
    char label[64];
    std::snprintf(label, sizeof label, "Color changes: %lld", static_cast<long long>(veka_state_get_int(cx, g->clicks)));
    VekaElement *minimap = g->minimap ? veka_frame(veka::sfml::render_texture_image(g->minimap), 200, 112)
                                      : veka_spacer();
    VekaElement *panel_items[] = {
        veka_font(veka_text("Veka in SFML"), VEKA_FONT_TITLE),
        veka_text(label),
        veka_button("Change color", change_color, g),
        veka_button("Clear", clear_balls, g),
        veka_text("Minimap (the game's texture):"),
        minimap,
        veka_spacer(),
    };
    VekaElement *panel = veka_background(
        veka_padding(veka_vstack(12, panel_items, sizeof panel_items / sizeof *panel_items), 16),
        veka_rgba(0.95f, 0.95f, 0.97f, 0.92f));
    VekaElement *row[] = {veka_frame(panel, 240, -1), veka_spacer()};
    return veka_hstack(0, row, 2);
}

void draw_scene(Game &g, float t) {
    g.scene.clear(sf::Color(24, 32, 70));
    sf::CircleShape sun(40.0f);
    sun.setFillColor(g.color);
    sun.setPosition({600.0f + std::sin(t) * 300.0f, 300.0f + std::cos(t) * 150.0f});
    g.scene.draw(sun);
    sf::CircleShape ball(12.0f);
    ball.setFillColor(sf::Color::White);
    for (const sf::Vector2f &b : g.balls) {
        ball.setPosition(b - sf::Vector2f(12.0f, 12.0f));
        g.scene.draw(ball);
    }
    g.scene.display();
}

}  // namespace

int main() {
    sf::RenderWindow window(sf::VideoMode({1280, 720}), "Veka in SFML");
    window.setVerticalSyncEnabled(true);

    Game game;
    if (!game.scene.resize({1280, 720})) return 1;

    VekaGpu *gpu = veka::sfml::gpu(window);
    if (!gpu) std::fprintf(stderr, "Veka on OpenGL: %s (pixel fallback)\n", veka_last_error());
    VekaHost *host = veka_host_new(gpu, setup, body, &game);
    if (!host) {
        std::fprintf(stderr, "Veka: %s\n", veka_last_error());
        return 1;
    }
    if (gpu) {
        game.minimap = veka::sfml::texture(host, game.scene.getTexture());
        veka_host_refresh(host);  // `body` reads `game.minimap`, made after the host
    }

    veka::sfml::Overlay overlay(window, host, gpu != nullptr);
    const char *shot = std::getenv("VEKA_SFML_SHOT");
    sf::Clock clock;
    bool running = true;
    while (running) {
        while (const std::optional event = window.pollEvent()) {
            if (event->is<sf::Event::Closed>()) running = false;
            if (overlay.handle(*event)) continue;  // taken by Veka
            if (const auto *m = event->getIf<sf::Event::MouseButtonPressed>())
                game.balls.push_back(window.mapPixelToCoords(m->position));
            if (const auto *r = event->getIf<sf::Event::Resized>())
                window.setView(sf::View(sf::FloatRect({0.0f, 0.0f}, sf::Vector2f(r->size))));
        }
        if (!running) break;
        const float t = clock.getElapsedTime().asSeconds();
        draw_scene(game, t);
        if (game.minimap) veka_texture_changed(game.minimap);

        window.clear();
        window.draw(sf::Sprite(game.scene.getTexture()));
        overlay.draw(t);
        // VEKA_SFML_SHOT=file.png: saves the window after a second and quits (to check without looking).
        if (shot && t > 1.0f) {
            sf::Texture copy(window.getSize());
            copy.update(window);
            if (!copy.copyToImage().saveToFile(shot)) std::fprintf(stderr, "cannot write %s\n", shot);
            running = false;
        }
        window.display();
    }
    // Veka frees its OpenGL objects in the window's context: before the window closes.
    if (!window.setActive(true)) std::fprintf(stderr, "no OpenGL context to free Veka\n");
    overlay.release();
    if (game.minimap) veka_texture_free(game.minimap);
    veka_host_free(host);
    window.close();
    return 0;
}
