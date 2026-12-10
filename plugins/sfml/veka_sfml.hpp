// veka_sfml.hpp: Veka inside an SFML 3 window (host mode, OpenGL). Header only.
//
// Future plugin `veka/sfml` (kind `host`): linked by the host, versioned with the library. Nothing in it is
// specific to one engine. See Docs/HOST_MODE.md and examples/c/hote_sfml.
//
//     sf::RenderWindow window(sf::VideoMode({1280, 720}), "Game");
//     VekaGpu *gpu = veka::sfml::gpu(window);               // NULL on macOS: Veka's own GPU
//     VekaHost *host = veka_host_new(gpu, setup, body, user);
//     veka::sfml::Overlay overlay(window, host, gpu != nullptr);
//     while (window.isOpen()) {
//         while (const std::optional event = window.pollEvent()) {
//             if (overlay.handle(*event)) continue;          // taken by Veka
//             game_handle(*event);
//         }
//         window.clear();
//         game_draw(window);
//         overlay.draw(clock.getElapsedTime().asSeconds()); // the interface over the game
//         window.display();
//     }
//     overlay.release();                                // before the window closes
//     veka_host_free(host);
//     window.close();
//
// Rules of OpenGL hosts: every Veka call happens with the window's context active (`overlay` does it);
// Veka puts back the OpenGL state it changes that SFML cannot reset itself, and `overlay.draw` calls
// `resetGLStates()` for the rest.
#pragma once

#include <SFML/Graphics.hpp>
#include <SFML/Window/Context.hpp>

#include <array>
#include <cstdint>
#include <optional>
#include <vector>

#include "veka.h"

namespace veka::sfml {

// ---- GPU ----------------------------------------------------------------------------------------------

inline const void *get_gl_function(const char *name, void *) {
    return reinterpret_cast<const void *>(sf::Context::getFunction(name));
}

// Veka in the window's OpenGL context (Windows, Linux). NULL on error (`veka_last_error`); on macOS, SFML's
// OpenGL is not available to Veka: give NULL to `veka_host_new` and use `veka_host_render_rgba`.
inline VekaGpu *gpu(sf::RenderWindow &window) {
    if (!window.setActive(true)) return nullptr;
    return veka_gpu_from_opengl(get_gl_function, nullptr);
}

// ---- Events -------------------------------------------------------------------------------------------

// The modifiers held now.
inline uint32_t modifiers() {
    using K = sf::Keyboard::Key;
    auto down = [](K a, K b) { return sf::Keyboard::isKeyPressed(a) || sf::Keyboard::isKeyPressed(b); };
    uint32_t m = 0;
    if (down(K::LShift, K::RShift)) m |= VEKA_MODIFIER_SHIFT;
    if (down(K::LControl, K::RControl)) m |= VEKA_MODIFIER_CONTROL;
    if (down(K::LAlt, K::RAlt)) m |= VEKA_MODIFIER_OPTION;
    if (down(K::LSystem, K::RSystem)) m |= VEKA_MODIFIER_META;
    return m;
}

inline bool is_modifier(sf::Keyboard::Key k) {
    using K = sf::Keyboard::Key;
    return k == K::LShift || k == K::RShift || k == K::LControl || k == K::RControl || k == K::LAlt ||
           k == K::RAlt || k == K::LSystem || k == K::RSystem;
}

// An SFML key as a Veka key (`VEKA_KEY_*` or the lowercase character it writes), 0 if Veka has none.
inline uint32_t key(sf::Keyboard::Key k) {
    using K = sf::Keyboard::Key;
    const int i = static_cast<int>(k);
    if (k >= K::A && k <= K::Z) return 'a' + static_cast<uint32_t>(i - static_cast<int>(K::A));
    if (k >= K::Num0 && k <= K::Num9) return '0' + static_cast<uint32_t>(i - static_cast<int>(K::Num0));
    if (k >= K::Numpad0 && k <= K::Numpad9) return '0' + static_cast<uint32_t>(i - static_cast<int>(K::Numpad0));
    if (k >= K::F1 && k <= K::F15) return VEKA_KEY_F1 + static_cast<uint32_t>(i - static_cast<int>(K::F1));
    switch (k) {
    case K::Enter: return VEKA_KEY_ENTER;
    case K::Tab: return VEKA_KEY_TAB;
    case K::Escape: return VEKA_KEY_ESCAPE;
    case K::Backspace: return VEKA_KEY_BACKSPACE;
    case K::Delete: return VEKA_KEY_DELETE;
    case K::Insert: return VEKA_KEY_INSERT;
    case K::Left: return VEKA_KEY_LEFT;
    case K::Right: return VEKA_KEY_RIGHT;
    case K::Up: return VEKA_KEY_UP;
    case K::Down: return VEKA_KEY_DOWN;
    case K::Home: return VEKA_KEY_HOME;
    case K::End: return VEKA_KEY_END;
    case K::PageUp: return VEKA_KEY_PAGE_UP;
    case K::PageDown: return VEKA_KEY_PAGE_DOWN;
    case K::Space: return ' ';
    case K::Comma: return ',';
    case K::Period: return '.';
    case K::Hyphen: case K::Subtract: return '-';
    case K::Equal: return '=';
    case K::Add: return '+';
    case K::Multiply: return '*';
    case K::Slash: case K::Divide: return '/';
    case K::Backslash: return '\\';
    case K::Semicolon: return ';';
    case K::Apostrophe: return '\'';
    case K::Grave: return '`';
    case K::LBracket: return '[';
    case K::RBracket: return ']';
    default: return 0;
    }
}

// Veka's points per wheel notch (3 lines of 20 points, as Veka's own windows).
inline constexpr float wheel_notch = 60.0f;

// An SFML event as a Veka event, or nothing if Veka has no use for it. `origin` is the top-left of the Veka
// area in the window and `scale` the display scale (window pixels per point).
inline std::optional<VekaHostEvent> event(const sf::Event &e, sf::Vector2f origin = {}, float scale = 1.0f) {
    VekaHostEvent v{};
    auto at = [&](sf::Vector2i p) {
        v.x = (static_cast<float>(p.x) - origin.x) / scale;
        v.y = (static_cast<float>(p.y) - origin.y) / scale;
    };
    auto button = [](sf::Mouse::Button b) -> std::optional<uint32_t> {
        switch (b) {
        case sf::Mouse::Button::Left: return 0;
        case sf::Mouse::Button::Right: return 1;
        case sf::Mouse::Button::Middle: return 2;
        default: return std::nullopt;
        }
    };
    if (const auto *m = e.getIf<sf::Event::MouseMoved>()) {
        v.kind = VEKA_HOST_EVENT_KIND_POINTER_MOVED;
        at(m->position);
    } else if (const auto *m = e.getIf<sf::Event::MouseButtonPressed>()) {
        const auto b = button(m->button);
        if (!b) return std::nullopt;
        v.kind = VEKA_HOST_EVENT_KIND_POINTER_DOWN;
        v.button = *b;
        at(m->position);
    } else if (const auto *m = e.getIf<sf::Event::MouseButtonReleased>()) {
        const auto b = button(m->button);
        if (!b) return std::nullopt;
        v.kind = VEKA_HOST_EVENT_KIND_POINTER_UP;
        v.button = *b;
        at(m->position);
    } else if (e.is<sf::Event::MouseLeft>()) {
        v.kind = VEKA_HOST_EVENT_KIND_POINTER_LEFT;
    } else if (const auto *w = e.getIf<sf::Event::MouseWheelScrolled>()) {
        v.kind = VEKA_HOST_EVENT_KIND_SCROLL;
        at(w->position);
        // SFML: positive delta is the wheel up (or right); Veka: positive dy scrolls the content up.
        if (w->wheel == sf::Mouse::Wheel::Vertical)
            v.dy = -w->delta * wheel_notch;
        else
            v.dx = w->delta * wheel_notch;
        v.phase = 0;
    } else if (const auto *k = e.getIf<sf::Event::KeyPressed>()) {
        if (is_modifier(k->code)) {
            v.kind = VEKA_HOST_EVENT_KIND_MODIFIERS;
            v.modifiers = modifiers();
            return v;
        }
        v.kind = VEKA_HOST_EVENT_KIND_KEY_DOWN;
        v.key = key(k->code);
        if (v.key == 0) return std::nullopt;
        v.modifiers = (k->shift ? VEKA_MODIFIER_SHIFT : 0u) | (k->control ? VEKA_MODIFIER_CONTROL : 0u) |
                      (k->alt ? VEKA_MODIFIER_OPTION : 0u) | (k->system ? VEKA_MODIFIER_META : 0u);
    } else if (const auto *k = e.getIf<sf::Event::KeyReleased>()) {
        if (is_modifier(k->code)) {
            v.kind = VEKA_HOST_EVENT_KIND_MODIFIERS;
            v.modifiers = modifiers();
            return v;
        }
        v.kind = VEKA_HOST_EVENT_KIND_KEY_UP;
        v.key = key(k->code);
        if (v.key == 0) return std::nullopt;
        v.modifiers = modifiers();
    } else if (const auto *t = e.getIf<sf::Event::TextEntered>()) {
        // Control characters (Backspace, Enter, Tab, Ctrl+letter) come as keys.
        if (t->unicode < 0x20 || t->unicode == 0x7F) return std::nullopt;
        v.kind = VEKA_HOST_EVENT_KIND_CHAR;
        v.character = static_cast<uint32_t>(t->unicode);
    } else if (e.is<sf::Event::FocusLost>()) {
        v.kind = VEKA_HOST_EVENT_KIND_FOCUS_LOST;
    } else if (e.is<sf::Event::FocusGained>()) {
        v.kind = VEKA_HOST_EVENT_KIND_FOCUS_GAINED;
    } else {
        return std::nullopt;
    }
    return v;
}

// ---- Cursor -------------------------------------------------------------------------------------------

// Shows Veka's cursor on the window. SFML needs the cursor alive while it is shown: keep this object.
class Cursors {
public:
    void apply(sf::Window &window, VekaCursor c) {
        if (current_ == static_cast<int>(c)) return;
        auto &slot = cursors_[static_cast<size_t>(c) % cursors_.size()];
        if (!slot) slot = sf::Cursor::createFromSystem(type(c));
        if (slot) window.setMouseCursor(*slot);
        current_ = static_cast<int>(c);
    }

    // The host shows its own cursor again (the pointer is the game's): call `apply` to give it back.
    void forget() { current_ = -1; }

    static sf::Cursor::Type type(VekaCursor c) {
        using T = sf::Cursor::Type;
        switch (c) {
        case VEKA_CURSOR_TEXT: return T::Text;
        case VEKA_CURSOR_POINTING_HAND:
        case VEKA_CURSOR_OPEN_HAND:
        case VEKA_CURSOR_CLOSED_HAND: return T::Hand;
        case VEKA_CURSOR_RESIZE_HORIZONTAL: return T::SizeHorizontal;
        case VEKA_CURSOR_RESIZE_VERTICAL: return T::SizeVertical;
        case VEKA_CURSOR_NOT_ALLOWED: return T::NotAllowed;
        case VEKA_CURSOR_RESIZE_ALL: return T::SizeAll;
        case VEKA_CURSOR_RESIZE_NWSE: return T::SizeTopLeftBottomRight;
        case VEKA_CURSOR_RESIZE_NESW: return T::SizeBottomLeftTopRight;
        case VEKA_CURSOR_CROSSHAIR: return T::Cross;
        default: return T::Arrow;
        }
    }

private:
    std::array<std::optional<sf::Cursor>, 12> cursors_{};
    int current_ = -1;
};

// ---- Textures -----------------------------------------------------------------------------------------

inline VekaTextureFormat format(const sf::Texture &t) {
    return t.isSrgb() ? VEKA_TEXTURE_FORMAT_RGBA8_UNORM_SRGB : VEKA_TEXTURE_FORMAT_RGBA8_UNORM;
}

// An SFML texture shown by Veka (`veka_image_texture`), without copy. Free it with `veka_texture_free`
// before the host; the texture stays alive until then. After drawing into it, call `veka_texture_changed`.
inline VekaTexture *texture(VekaHost *host, const sf::Texture &t) {
    const sf::Vector2u s = t.getSize();
    return veka_texture_from_native(host, t.getNativeHandle(), s.x, s.y, format(t));
}

// An image view of an SFML texture, resizable (give it a size with `veka_frame`).
inline VekaElement *image(const VekaTexture *t) {
    return veka_modifier(veka_image_texture(t), "resizable", nullptr, 0);
}

// The picture of an `sf::RenderTexture` (the game's viewport), resizable: OpenGL draws it upside down, so
// it is shown flipped. `filter`: `VEKA_FILTER_AUTO` is `setSmooth(scale < 1)` (smooth when reduced, sharp
// pixels at 100 % or more), `VEKA_FILTER_NEAREST` always sharp.
inline VekaElement *render_texture_image(const VekaTexture *t, VekaFilter filter = VEKA_FILTER_LINEAR) {
    VekaElement *e = veka_image_texture_region(t, 0.0f, 1.0f, 1.0f, 0.0f);
    return veka_modifier(veka_image_texture_filter(e, filter), "resizable", nullptr, 0);
}

// ---- The overlay --------------------------------------------------------------------------------------

// Veka over the whole window: events, cursor, size and drawing. The host keeps ownership of `host`.
class Overlay {
public:
    // `on_window_gpu`: the host was made with `veka::sfml::gpu(window)`; Veka then draws straight into an
    // OpenGL texture. Otherwise (macOS, or no OpenGL 3.3) Veka draws on its own GPU and the overlay copies
    // the pixels (`veka_host_render_rgba`). `scale`: points to pixels (1 on a standard screen, 2 to draw
    // Veka twice as big).
    Overlay(sf::RenderWindow &window, VekaHost *host, bool on_window_gpu, float scale = 1.0f)
        : window_(window), host_(host), scale_(scale), on_window_gpu_(on_window_gpu) {
        resize(window.getSize());
    }

    // Gives the event to Veka and returns true if Veka took it (do not act on it yourself).
    bool handle(const sf::Event &e) {
        if (const auto *r = e.getIf<sf::Event::Resized>()) {
            resize(r->size);
            return false;
        }
        const auto v = event(e, {}, scale_);
        if (!v) return false;
        if (!window_.setActive(true)) return false;
        const uint32_t taken = veka_host_event(host_, &*v);
        if (v->kind == VEKA_HOST_EVENT_KIND_POINTER_MOVED) {
            if (veka_host_wants(host_) & VEKA_TAKEN_POINTER)
                cursors_.apply(window_, veka_host_cursor(host_));
            else if (!game_cursor_)
                cursors_.apply(window_, VEKA_CURSOR_ARROW);
        }
        return taken != 0;
    }

    // Draws Veka (only when something changed) and composites it over the window's content.
    // `now`: the host's time in seconds.
    void draw(double now) {
        if (!target_ || !window_.setActive(true)) return;
        const sf::Vector2u s = target_->getSize();
        if (on_window_gpu_) {
            VekaHostTarget t{};
            t.handle = target_->getNativeHandle();
            t.width = s.x;
            t.height = s.y;
            t.format = format(*target_);
            t.keep = false;  // Veka clears its texture and draws only when something changed.
            veka_host_render(host_, now, &t);
            window_.resetGLStates();
        } else {
            pixels_.resize(static_cast<size_t>(s.x) * s.y * 4);
            uint32_t w = 0, h = 0;
            if (veka_host_render_rgba(host_, now, pixels_.data(), pixels_.size(), &w, &h) == 1 && w == s.x &&
                h == s.y)
                target_->update(pixels_.data());
        }
        sf::Sprite sprite(*target_);
        // Veka's picture is premultiplied by alpha.
        window_.draw(sprite, sf::RenderStates(sf::BlendMode(sf::BlendMode::Factor::One,
                                                            sf::BlendMode::Factor::OneMinusSrcAlpha)));
    }

    // When true, the cursor is left to the host where Veka does not want the pointer.
    void set_game_cursor(bool game) { game_cursor_ = game; }

    // Releases the overlay's texture; call before `veka_host_free`, and both before the window closes:
    // Veka frees its OpenGL objects in the window's context.
    void release() {
        if (window_.setActive(true)) target_.reset();
    }

private:
    void resize(sf::Vector2u size) {
        if (size.x == 0 || size.y == 0) return;
        if (!window_.setActive(true)) return;
        target_.emplace();
        if (!target_->resize(size)) {
            target_.reset();
            return;
        }
        veka_host_resize(host_, static_cast<float>(size.x) / scale_, static_cast<float>(size.y) / scale_,
                         scale_);
    }

    sf::RenderWindow &window_;
    VekaHost *host_;
    float scale_;
    bool on_window_gpu_;
    std::optional<sf::Texture> target_;
    std::vector<std::uint8_t> pixels_;
    Cursors cursors_;
    bool game_cursor_ = false;
};

}  // namespace veka::sfml
