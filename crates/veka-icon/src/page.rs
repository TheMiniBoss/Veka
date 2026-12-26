//! The page of Icon Creator: the icon in the middle, and one panel with its layers and the settings of the
//! selected one. The project is at the top, with the button that gives it the icon.

use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use veka::graphics::Image as Picture8;
use veka::prelude::*;
use veka::ui::localized_format;
use veka::ui::views::{Material, list, list_parts_from_children, stack_aligned};

use crate::compose::{Picture, compose, mac_framed, mac_tile_side};
use crate::export::{ASSETS_DIR, ICO_FILE, PNG_FILE, replaced, write_icons};
use crate::model::{Icon, Kind, Layer, Rgb, WavesColors, WavesStyle};
use crate::render::Renderer;
use crate::session::{SESSION, Session, add_asset, open_project};

/// The table of the page's translations, apart from those of the app that shows it.
const TABLE: &str = "veka-icon";
const STRINGS: &str = include_str!("Localizable.vktrad");

/// The most symbols the picker shows: a search narrows them.
const PICKED: usize = 160;
/// The pixels of the large preview, shown at 200 points on a Retina screen.
const PREVIEW: u32 = 400;
/// The small previews, in points.
const SMALL: [u32; 3] = [64, 32, 16];

/// What a layer is made of: one of these at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Made {
    Plain,
    Glass,
    Waves,
}

impl Made {
    fn of(layer: &Layer) -> Self {
        match (layer.waves, layer.glass) {
            (true, _) => Made::Waves,
            (false, true) => Made::Glass,
            (false, false) => Made::Plain,
        }
    }
}

/// Loads the page's translations. An app calls it once, before it shows the page.
pub fn load_strings() {
    match veka::ui::StringCatalog::parse(STRINGS) {
        Ok(catalog) => veka::ui::add_string_catalog_to(TABLE, catalog),
        Err(e) => eprintln!("Icon Creator's translations: {e}"),
    }
}

/// The page, for an app's window (`System::view_in`), in the language of the view that holds it.
/// `projects` are the names and paths of the projects the app knows, offered at the top.
pub fn page(projects: Vec<(String, PathBuf)>) -> Element {
    let projects = Rc::new(projects);
    component(move || view(&projects)).string_table(Some(TABLE))
}

/// The drawn icon, kept while nothing changes.
struct Preview {
    large: Picture8,
    small: Vec<(u32, Picture8)>,
    errors: Vec<String>,
}

/// Kept for the life of the program: its graphics device is never dropped while a thread ends.
static RENDERER: Mutex<Option<Renderer>> = Mutex::new(None);

/// The last preview, and what it was drawn from: the icon, the project's folder and the platform.
type Previewed = (Icon, PathBuf, bool, Rc<Preview>);

thread_local! {
    static PREVIEWED: RefCell<Option<Previewed>> = const { RefCell::new(None) };
}

/// Runs `f` with the renderer, made the first time.
fn with_renderer<T>(f: impl FnOnce(&mut Renderer) -> T) -> T {
    f(RENDERER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(Renderer::new))
}

/// The icon as macOS (`mac`) or Windows shows it, at the preview sizes.
fn preview(icon: &Icon, root: &Path, mac: bool) -> Result<Rc<Preview>, String> {
    let kept = PREVIEWED.with_borrow(|k| {
        k.as_ref()
            .filter(|(i, r, m, _)| i == icon && r == root && *m == mac)
            .map(|(.., p)| p.clone())
    });
    if let Some(p) = kept {
        return Ok(p);
    }
    let assets = root.join(ASSETS_DIR);
    let side = if mac { mac_tile_side(PREVIEW) } else { PREVIEW };
    let (pictures, matter, errors) = with_renderer(|r| {
        let (pictures, mut errors) = r.pictures(icon, &assets, side);
        let (matter, more) = r.matter(icon, side);
        errors.extend(more);
        (pictures, matter, errors)
    });
    let large = if mac {
        mac_framed(icon, &pictures, &matter, PREVIEW)
    } else {
        compose(icon, &pictures, &matter, PREVIEW)
    };
    let image = |p: &Picture| Picture8::from_rgba(p.width, p.height, p.rgba.clone());
    let drawn = Rc::new(Preview {
        large: image(&large)?,
        // Two pixels a point.
        small: SMALL
            .iter()
            .map(|&s| Ok((s, image(&large.resized(s * 2, s * 2))?)))
            .collect::<Result<_, String>>()?,
        errors,
    });
    PREVIEWED.set(Some((icon.clone(), root.to_path_buf(), mac, drawn.clone())));
    Ok(drawn)
}

/// Changes the icon or the selection, saving the icon if it changed.
fn change(session: State<Session>, message: State<String>, edit: impl FnOnce(&mut Session)) {
    let failed = session.update(|s| {
        let before = s.icon.clone();
        edit(s);
        let failed = (s.icon != before).then(|| s.save().err()).flatten();
        SESSION.set(s.clone());
        failed
    });
    if let Some(e) = failed {
        message.set(e);
    }
}

/// A binding on a value of the selected layer.
fn of_layer<T: 'static>(
    session: State<Session>,
    message: State<String>,
    get: impl Fn(&Layer) -> T + 'static,
    set: impl Fn(&mut Layer, T) + 'static,
    or: impl Fn() -> T + 'static,
) -> Bind<T> {
    Bind::new(
        move || {
            session.with(|s| {
                s.selected
                    .and_then(|i| s.icon.layers.get(i))
                    .map_or_else(&or, &get)
            })
        },
        move |v| {
            change(session, message, |s| {
                if let Some(l) = s.selected.and_then(|i| s.icon.layers.get_mut(i)) {
                    set(l, v);
                }
            })
        },
    )
}

/// The layer added on top of the others, and selected.
fn add_layer(session: State<Session>, message: State<String>, layer: Layer) {
    with_animation(Animation::snappy(), || {
        change(session, message, |s| {
            s.icon.layers.push(layer);
            s.selected = Some(s.icon.layers.len() - 1);
        })
    });
}

/// Asks for a file of one of `extensions` and adds it as a layer.
fn add_file(session: State<Session>, message: State<String>, extensions: &[&str], title: &str, svg: bool) {
    let extensions: Vec<String> = extensions.iter().map(ToString::to_string).collect();
    let Some(file) = veka::app::open_file_dialog(&extensions, title) else {
        return;
    };
    let assets = session.with(|s| s.root.join(ASSETS_DIR));
    match add_asset(&assets, Path::new(&file)) {
        Ok(name) => add_layer(
            session,
            message,
            if svg {
                Layer::svg(&name)
            } else {
                Layer::image(&name)
            },
        ),
        Err(e) => message.set(e),
    }
}

/// Opens the project at `path` in the page.
fn choose(session: State<Session>, message: State<String>, path: &Path) {
    match open_project(path) {
        Ok(()) => {
            session.set(SESSION.with_borrow(Clone::clone));
            message.set(String::new());
        }
        Err(e) => message.set(e),
    }
}

/// Writes the PNG and the ICO into the project.
fn write(session: State<Session>, message: State<String>, done: &str) {
    let s = session.get();
    let Some(path) = s.project else { return };
    let written = veka_project::Project::open(&path)
        .map_err(|e| format!("{e:?}"))
        .and_then(|mut p| with_renderer(|r| write_icons(&mut p, &s.icon, r)));
    message.set(match written {
        Ok(()) => done.to_string(),
        Err(e) => e,
    });
}

fn view(projects: &[(String, PathBuf)]) -> Element {
    let session = State::new_with(|| SESSION.with_borrow(Clone::clone));
    let message = State::new(String::new());
    let picking = State::new(None);
    let query = State::new(String::new());
    let mac = State::new(true);
    let confirm = State::new(false);
    let more = State::new(false);
    // What writing the icons would replace, found when asked to.
    let other = State::new(String::new());

    let s = session.get();
    let open_title = localized_format("Open a Veka project", &[]);
    let open = move || {
        let title = open_title.clone();
        Button("Open…", move || {
            if let Some(file) = veka::app::open_file_dialog(&["veka".to_string()], &title) {
                choose(session, message, Path::new(&file));
            }
        })
    };
    if s.project.is_none() {
        let mut actions: Vec<Element> = projects
            .iter()
            .take(5)
            .map(|(name, path)| {
                let path = path.clone();
                Button(name.clone(), move || choose(session, message, &path))
            })
            .collect();
        actions.push(open());
        let failed = message.get();
        return VStack![
            ContentUnavailableView::new("No project", "square.dashed")
                .description("Choose a project to make its icon.")
                .actions(actions)
                .into_element(),
            Text(failed).font(Font::Caption).foreground(Color::Red),
        ]
        .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY));
    }

    let center = match picking.get() {
        Some(pick) => picker(session, message, picking, pick, query).id("picker"),
        None => previews(session, mac).id("previews"),
    }
    .transition(Transition::scale(0.96).combined(Transition::opacity()));
    let whole = || Flex::new().max(f32::INFINITY);
    VStack![spacing: 0.0;
        top_bar(projects, &s.name, session, message, confirm, other, open()),
        HStack![spacing: 0.0;
            center.frame_flex(whole(), whole()),
            Panel::new(vec![
                layers(&s, session, message, picking),
                Divider(),
                ScrollView![inspector(&s, session, message, picking, more).padding(Spacing::Medium)]
                    .frame_flex(Flex::new(), whole()),
            ])
            .into_element()
            .frame_width(300),
        ]
        .frame_flex(whole(), whole()),
    ]
}

/// The most rows of the list of layers shown at once: more of them scroll.
const LAYER_ROWS: usize = 5;

/// The row of the background, in the list of the layers (a layer's is its index).
const BACKGROUND_ROW: i64 = -1;

/// The layers from the front to the back, the background, and the actions on the selected one.
fn layers(
    s: &Session,
    session: State<Session>,
    message: State<String>,
    picking: State<Option<Pick>>,
) -> Element {
    let mut rows: Vec<Element> = Vec::new();
    for (i, layer) in s.icon.layers.iter().enumerate().rev() {
        let thumbnail = match layer.kind {
            Kind::Symbol => SystemImage(layer.source.clone()),
            Kind::Svg => SystemImage("doc"),
            Kind::Image => SystemImage("photo"),
        };
        let hidden = layer.hidden;
        let eye = ButtonWith(SystemImage(if hidden { "eye.slash" } else { "eye" }), move || {
            change(session, message, |s| {
                if let Some(l) = s.icon.layers.get_mut(i) {
                    l.hidden = !l.hidden;
                }
            })
        })
        .button_style(ButtonStyle::Plain)
        .accessibility_label(if hidden { "Show layer" } else { "Hide layer" });
        let content = HStack![spacing: Spacing::Small;
            thumbnail.frame(20, 20),
            Text(layer.source.clone()).line_limit(1),
            Spacer(),
            eye,
        ];
        rows.push(content.id(i as i64));
    }
    let background = HStack![spacing: Spacing::Small;
        SystemImage("square.fill").foreground(s.icon.background.top.color()).frame(20, 20),
        Text("Background"),
        Spacer(),
    ];
    rows.push(background.id(BACKGROUND_ROW));
    let chosen = s.selected.map_or(BACKGROUND_ROW, |i| i as i64);
    let selection = ListSelection::Single {
        get: Rc::new(move || Some(Key::from(chosen))),
        set: Rc::new(move |key| {
            if let Some(Key::Int(i)) = key {
                select(session, message, usize::try_from(i).ok());
            }
        }),
    };

    let svg_title = localized_format("Add an SVG to the icon", &[]);
    let image_title = localized_format("Add an image to the icon", &[]);
    let add = MenuWithIcon(
        "Add layer",
        "plus",
        vec![
            Button("Symbol", move || picking.set(Some(Pick::Add))),
            Button("SVG file…", move || {
                add_file(session, message, &["svg"], &svg_title, true)
            }),
            Button("Image file…", move || {
                add_file(session, message, &["png", "jpg", "jpeg"], &image_title, false)
            }),
        ],
    );
    let shown = (s.icon.layers.len() + 1).min(LAYER_ROWS);
    VStack![alignment: Alignment::Leading, spacing: Spacing::Small;
        list(selection, list_parts_from_children(rows))
            .list_style(ListStyle::Sidebar)
            .frame_height(shown as f32 * 32.0 + 16.0),
        layer_toolbar(add, s.selected.is_some(), session, message),
    ]
    .into_element()
}

/// The project, and the button that gives it the icon.
fn top_bar(
    projects: &[(String, PathBuf)],
    name: &str,
    session: State<Session>,
    message: State<String>,
    confirm: State<bool>,
    other: State<String>,
    open: Element,
) -> Element {
    let mut choices: Vec<Element> = projects
        .iter()
        .map(|(name, path)| {
            let path = path.clone();
            Button(name.clone(), move || choose(session, message, &path))
        })
        .collect();
    choices.push(open);
    HStack![spacing: Spacing::Small;
        Menu(name.to_string(), choices).fixed_size(),
        Spacer(),
        Text(message.get()).font(Font::Caption).foreground(Token::Foreground.secondary()).line_limit(2),
        use_button(session, message, confirm, other),
    ]
    .padding(Spacing::Medium)
}

/// The shape of one button of the layer toolbar. `elastic` when the button has no surface of its own, to
/// swell under a press.
fn toolbar_shape(button: Element, id: &str, shape: Shape, elastic: bool) -> Element {
    button
        .material(Material::panel().shape(shape).elastic(elastic))
        .material_id(id)
}

/// Under the list: the add button and, with a layer selected, the actions on it, which grow out of the add
/// button and go back into it. The two that order the layers are one shape (VG-MATERIAL-06).
fn layer_toolbar(add: Element, selected: bool, session: State<Session>, message: State<String>) -> Element {
    // A menu button has its own matter; the group's shape under it is what the actions grow out of.
    let add = add
        .label_style(LabelStyle::IconOnly)
        .accessibility_label("Add layer")
        .help("Add layer");
    let mut items = vec![toolbar_shape(add, "add", Shape::Circle, false)];
    if selected {
        // Toward the front (1) or the back (-1).
        let moved = move |by: isize| {
            change(session, message, |s| {
                let Some(i) = s.selected else { return };
                let to = i.saturating_add_signed(by);
                if to != i && to < s.icon.layers.len() {
                    s.icon.layers.swap(i, to);
                    s.selected = Some(to);
                }
            })
        };
        let button = |symbol: &str, label: &str, action: Box<dyn Fn()>| {
            ButtonWith(SystemImage(symbol), action)
                .button_style(ButtonStyle::Plain)
                .frame(32.0, 32.0)
                .help(label.to_string())
                .accessibility_label(label.to_string())
        };
        let forward = button("arrow.up", "Bring forward", Box::new(move || moved(1)));
        let backward = button("arrow.down", "Send backward", Box::new(move || moved(-1)));
        let delete = button(
            "trash",
            "Delete layer",
            Box::new(move || {
                with_animation(Animation::snappy(), || {
                    change(session, message, |s| {
                        if let Some(i) = s.selected.filter(|&i| i < s.icon.layers.len()) {
                            s.icon.layers.remove(i);
                            s.selected = i.checked_sub(1);
                        }
                    })
                })
            }),
        );
        items.push(
            HStack![spacing: 0.0;
                toolbar_shape(forward, "forward", Shape::Circle, true).material_union("order"),
                toolbar_shape(backward, "backward", Shape::Circle, true).material_union("order"),
            ]
            .into_element(),
        );
        items.push(toolbar_shape(delete, "delete", Shape::Circle, true));
    }
    stack(Axis::Horizontal, Spacing::Small, items).material_group(8.0, Material::panel())
}

/// Selects a layer, or the background (`None`): the toolbar's shapes follow.
fn select(session: State<Session>, message: State<String>, layer: Option<usize>) {
    with_animation(Animation::snappy(), || {
        change(session, message, |s| s.selected = layer)
    });
}

/// The icon on a light and a dark background, and its small sizes.
fn previews(session: State<Session>, mac: State<bool>) -> Element {
    let (icon, root) = session.with(|s| (s.icon.clone(), s.root.clone()));
    let platform = Picker("", mac, [(true, "macOS"), (false, "Windows")]).fixed_size();
    let drawn = preview(&icon, &root, mac.get());
    let shown = match &drawn {
        Err(e) => Text(e.clone()).foreground(Color::Red),
        Ok(p) => {
            let tile = |background: Color, size: f32| {
                Image(p.large.clone())
                    .resizable()
                    .frame(size, size)
                    .padding(size * 0.08)
                    .background_shape(background, Shape::RoundedRectangle(CornerRadii::all(16.0)))
            };
            // Side by side, as large as the column lets them.
            let tiles = [200.0, 144.0, 84.0]
                .map(|size| {
                    HStack![spacing: Spacing::Medium;
                        tile(Color::rgb(0.93, 0.93, 0.95), size),
                        tile(Color::rgb(0.11, 0.11, 0.12), size),
                    ]
                    .into_element()
                })
                .into();
            let small: Vec<Element> = p
                .small
                .iter()
                .map(|(points, image)| {
                    VStack![spacing: Spacing::Xxs;
                        Image(image.clone()).resizable().frame(*points as f32, *points as f32),
                        Text(format!("{points}")).font(Font::Caption).foreground(Token::Foreground.secondary()),
                    ]
                    .into_element()
                })
                .collect();
            VStack![spacing: Spacing::Large;
                ViewThatFits(Axis::Horizontal, tiles),
                stack(Axis::Horizontal, Spacing::Large, small),
                Text(p.errors.join("\n")).font(Font::Caption).foreground(Color::Red),
            ]
            .into_element()
        }
    };

    // In a window too low for it all, the previews scroll between the platform and the button.
    let shown = ViewThatFits(
        Axis::Vertical,
        vec![
            shown.clone(),
            ScrollView![shown.frame_flex(Flex::new().max(f32::INFINITY), Flex::new())].into_element(),
        ],
    );
    VStack![spacing: Spacing::Medium;
        Spacer(),
        shown,
        Spacer(),
        platform,
    ]
    .padding(Spacing::Medium)
}

/// Writes the icon into the project, asking first when it would replace another one.
fn use_button(
    session: State<Session>,
    message: State<String>,
    confirm: State<bool>,
    other: State<String>,
) -> Element {
    let done = localized_format("The project's icon is up to date.", &[]);
    let done_again = done.clone();
    let update = Button("Use this icon", move || {
        let path = session.with(|s| s.project.clone());
        let others = path
            .and_then(|p| veka_project::Project::open(&p).ok())
            .and_then(|p| replaced(&p));
        match others {
            Some(found) => {
                other.set(found);
                confirm.set(true);
            }
            None => write(session, message, &done),
        }
    })
    .button_style(ButtonStyle::Prominent);
    let found = other.get();
    let warning = if found == PNG_FILE || found == ICO_FILE {
        localized_format(
            "“%@” wasn't made by Icon Creator. It will be overwritten.",
            &[found.into()],
        )
    } else {
        localized_format(
            "The project's icon is “%@”. It becomes the new one, and that file stays.",
            &[found.into()],
        )
    };
    update.confirmation_dialog(
        "Replace the project's icon?",
        true,
        confirm,
        vec![
            AlertAction::destructive("Replace", move || write(session, message, &done_again)),
            AlertAction::cancel("Cancel"),
        ],
        Some(&warning),
    )
}

/// What the picker does with the chosen symbol.
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    /// Adds it as a new layer.
    Add,
    /// Gives it to the selected symbol layer.
    Change,
}

/// A search and a grid of the symbols: choosing one does what `pick` asks.
fn picker(
    session: State<Session>,
    message: State<String>,
    picking: State<Option<Pick>>,
    pick: Pick,
    query: State<String>,
) -> Element {
    let q = query.get();
    let names: Vec<String> = veka::symbols::search(&q)
        .into_iter()
        .take(PICKED)
        .map(|s| s.name.clone())
        .collect();
    let cells = ForEach(names, move |name: &String| {
        let chosen = name.clone();
        ButtonWith(SystemImage(name.clone()).font(Font::Title), move || {
            let name = chosen.clone();
            picking.set(None);
            let replaces = pick == Pick::Change
                && session.with(|s| {
                    s.selected
                        .and_then(|i| s.icon.layers.get(i))
                        .is_some_and(|l| l.kind == Kind::Symbol)
                });
            if replaces {
                change(session, message, |s| {
                    if let Some(l) = s.selected.and_then(|i| s.icon.layers.get_mut(i)) {
                        l.source = name;
                    }
                });
            } else {
                add_layer(session, message, Layer::symbol(&name));
            }
        })
        .button_style(ButtonStyle::Plain)
        .help(name.clone())
        .accessibility_label(name.clone())
        .frame(44, 44)
    });
    VStack![spacing: Spacing::Small;
        HStack![spacing: Spacing::Small;
            TextField("Search symbols", query).frame_flex(Flex::new().max(f32::INFINITY), Flex::new()),
            Button("Cancel", move || picking.set(None)),
        ],
        ScrollView![LazyVGrid(vec![GridItem::adaptive(48.0)], cells)]
            .id(q)
            .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY)),
    ]
    .padding(Spacing::Medium)
}

/// A number: a slider to try it, and a field for its exact value, `scale` times as large (100 for a percentage)
/// and followed by `unit`. The field takes more than the slider shows, within `range` times `scale`.
fn number_row(
    label: &str,
    unit: &'static str,
    scale: f64,
    bind: Bind<f64>,
    range: RangeInclusive<f64>,
) -> Element {
    let label = label.to_string();
    let name = label.clone();
    component(move || {
        // What is being typed, with the value it gave: anything else that changes the value replaces it.
        let typed: State<Option<(String, f64)>> = State::new(None);
        let written = move |v: f64| {
            let t = format!("{:.1}", v * scale);
            t.strip_suffix(".0").map_or(t.clone(), ToString::to_string)
        };
        let (value, to, range) = (bind.clone(), bind.clone(), range.clone());
        let text = Bind::new(
            move || {
                let now = (value.get)();
                typed
                    .get()
                    .filter(|(_, at)| *at == now)
                    .map_or_else(|| written(now), |(t, _)| t)
            },
            {
                let range = range.clone();
                move |t: String| {
                    if let Ok(v) = t.trim().replace(',', ".").parse::<f64>()
                        && v.is_finite()
                    {
                        (to.set)((v / scale).clamp(*range.start(), *range.end()));
                    }
                    typed.set(Some((t, (to.get)())));
                }
            },
        );
        VStack![alignment: Alignment::Leading, spacing: Spacing::Xxs;
            HStack![spacing: Spacing::Xs;
                Text(label.clone()),
                Spacer(),
                TextField("", text).accessibility_label(label.clone()).frame_width(60),
                Text(unit).foreground(Token::Foreground.secondary()).frame_width(16),
            ],
            Slider(bind.clone(), range).accessibility_label(label.clone()),
        ]
        .into_element()
    })
    .id(name)
}

/// The button that shows the settings used less often.
fn more_button(more: State<bool>) -> Element {
    let open = more.get();
    ButtonWith(
        Label(
            "More options",
            if open { "chevron.down" } else { "chevron.right" },
        ),
        move || with_animation(Animation::snappy(), || more.set(!more.get())),
    )
    .button_style(ButtonStyle::Plain)
}

/// A label and the menu that chooses its value.
fn menu_row<T: Clone + PartialEq + std::hash::Hash + 'static>(
    label: &str,
    bind: Bind<T>,
    options: Vec<(T, &'static str)>,
) -> Element {
    let picker = move || {
        Picker("", bind.clone(), options.clone())
            .picker_style(PickerStyle::Menu)
            .fixed_size()
            .accessibility_label(label.to_string())
    };
    // The name goes above a menu too wide for its row (in French), which would push past the panel's margins.
    ViewThatFits(
        Axis::Horizontal,
        vec![
            HStack![Text(label.to_string()), Spacer(), picker()].into_element(),
            VStack![alignment: Alignment::Leading, spacing: Spacing::Xxs; Text(label.to_string()), picker()]
                .into_element(),
        ],
    )
    .into_element()
}

/// The look of the waves of what the inspector shows: the selected layer, else the background.
fn shown_waves(s: &Session) -> &WavesStyle {
    let layer = s.selected.and_then(|i| s.icon.layers.get(i));
    layer.map_or(&s.icon.background.waves_style, |l| &l.waves_style)
}

fn shown_waves_mut(s: &mut Session) -> &mut WavesStyle {
    match s.selected.filter(|&i| i < s.icon.layers.len()) {
        Some(i) => &mut s.icon.layers[i].waves_style,
        None => &mut s.icon.background.waves_style,
    }
}

/// The settings of the waves of what the inspector shows.
fn waves_settings(session: State<Session>, message: State<String>, s: &Session) -> Vec<Element> {
    let style = *shown_waves(s);
    let colors = Bind::new(
        move || session.with(|s| shown_waves(s).colors),
        move |c| change(session, message, |s| shown_waves_mut(s).colors = c),
    );
    let mut rows = vec![menu_row(
        "Colors",
        colors,
        vec![
            (WavesColors::Veka, "Veka"),
            (WavesColors::Original, "Original"),
            (WavesColors::Amethyst, "Amethyst"),
            (WavesColors::Ocean, "Ocean"),
            (WavesColors::Aurora, "Aurora"),
            (WavesColors::Sunset, "Sunset"),
            (WavesColors::Silver, "Silver"),
            (WavesColors::Custom, "Custom"),
        ],
    )];
    if style.colors == WavesColors::Custom {
        let color = Bind::new(
            move || session.with(|s| shown_waves(s).color.color()),
            move |c| {
                change(session, message, |s| {
                    shown_waves_mut(s).color = Rgb::from_color(c)
                })
            },
        );
        rows.push(color_row("Waves color", color));
    }
    type Get = fn(&WavesStyle) -> f32;
    type Set = fn(&mut WavesStyle, f32);
    let slider = |label: &str, low: f64, high: f64, get: Get, set: Set| {
        let bind = Bind::new(
            move || session.with(|s| f64::from(get(shown_waves(s)))),
            move |v| change(session, message, |s| set(shown_waves_mut(s), v as f32)),
        );
        number_row(label, "%", 100.0, bind, low..=high)
    };
    rows.extend([
        slider("Wave size", 0.4, 2.5, |w| w.size, |w, v| w.size = v),
        slider("Relief", 0.0, 2.0, |w| w.relief, |w, v| w.relief = v),
        slider("Highlights", 0.0, 2.0, |w| w.highlights, |w, v| w.highlights = v),
        slider("Variation", 0.0, 1.0, |w| w.variation, |w, v| w.variation = v),
    ]);
    rows
}

fn color_row(label: &str, color: Bind<Color>) -> Element {
    HStack![
        Text(label.to_string()),
        Spacer(),
        ColorPicker("", color).supports_opacity(false)
    ]
    .into_element()
}

/// The settings of the background, or of the selected layer.
fn inspector(
    s: &Session,
    session: State<Session>,
    message: State<String>,
    picking: State<Option<Pick>>,
    more: State<bool>,
) -> Element {
    let title = |text: &str| Text(text.to_string()).font(Font::Headline);
    let Some(layer) = s.selected.and_then(|i| s.icon.layers.get(i)) else {
        let end = |bottom: bool| {
            Bind::new(
                move || {
                    session.with(|s| {
                        let b = &s.icon.background;
                        if bottom { b.bottom } else { b.top }.color()
                    })
                },
                move |c| {
                    change(session, message, |s| {
                        let b = &mut s.icon.background;
                        *if bottom { &mut b.bottom } else { &mut b.top } = Rgb::from_color(c);
                    })
                },
            )
        };
        let mut rows: Vec<Element> = vec![
            title("Background").into_element(),
            color_row("First color", end(false)),
            color_row("Second color", end(true)),
            number_row(
                "Angle",
                "°",
                1.0,
                Bind::new(
                    move || session.with(|s| f64::from(s.icon.background.angle)),
                    move |v| change(session, message, |s| s.icon.background.angle = v as f32),
                ),
                0.0..=360.0,
            ),
            more_button(more),
        ];
        if !more.get() {
            return stack_aligned(Axis::Vertical, Alignment::Leading, Spacing::Medium, rows);
        }
        rows.push(
            Toggle(
                "Abstract Waves",
                Bind::new(
                    move || session.with(|s| s.icon.background.waves),
                    move |on| change(session, message, |s| s.icon.background.waves = on),
                ),
            )
            .into_element(),
        );
        if s.icon.background.waves {
            rows.extend(waves_settings(session, message, s));
        }
        return stack_aligned(Axis::Vertical, Alignment::Leading, Spacing::Medium, rows);
    };

    let mut rows: Vec<Element> = vec![title("Layer"), Text(layer.source.clone()).line_limit(1)];
    if layer.kind == Kind::Symbol {
        rows.push(Button("Change symbol…", move || {
            picking.set(Some(Pick::Change))
        }));
    }
    if layer.kind == Kind::Svg {
        rows.push(Toggle(
            "Original colors",
            of_layer(
                session,
                message,
                |l| l.color.is_none(),
                |l, own| l.color = (!own).then_some(Rgb::WHITE),
                || true,
            ),
        ));
    }
    if layer.kind == Kind::Symbol || (layer.kind == Kind::Svg && layer.color.is_some()) {
        let color = of_layer(
            session,
            message,
            |l| l.color.unwrap_or(Rgb::WHITE).color(),
            |l, c| l.color = Some(Rgb::from_color(c)),
            || Color::White,
        );
        rows.push(color_row("Color", color));
    }

    // A number of the layer, with its value beside its name.
    type Get = fn(&Layer) -> f32;
    type Set = fn(&mut Layer, f32);
    let slider = |label: &str, low: f64, high: f64, unit: &'static str, get: Get, set: Set| {
        let bind = of_layer(
            session,
            message,
            move |l| f64::from(get(l)),
            move |l, v| set(l, v as f32),
            move || low,
        );
        number_row(
            label,
            unit,
            if unit == "%" { 100.0 } else { 1.0 },
            bind,
            low..=high,
        )
    };
    rows.push(slider("Size", 0.05, 1.5, "%", |l| l.size, |l, v| l.size = v));
    rows.push(more_button(more));
    if !more.get() {
        return stack_aligned(Axis::Vertical, Alignment::Leading, Spacing::Medium, rows);
    }
    if layer.kind != Kind::Image {
        let made = of_layer(
            session,
            message,
            Made::of,
            |l, made| {
                l.glass = made == Made::Glass;
                l.waves = made == Made::Waves;
            },
            || Made::Plain,
        );
        rows.push(menu_row(
            "Material",
            made,
            vec![
                (Made::Plain, "None"),
                (Made::Glass, "Liquid Glass"),
                (Made::Waves, "Abstract Waves"),
            ],
        ));
        if layer.waves {
            rows.extend(waves_settings(session, message, s));
        }
    }

    if layer.kind == Kind::Symbol {
        rows.push(slider(
            "Weight",
            100.0,
            900.0,
            "",
            |l| f32::from(l.weight),
            |l, v| l.weight = v.round() as u16,
        ));
    }
    rows.extend([
        slider("Horizontal", -0.5, 0.5, "%", |l| l.x, |l, v| l.x = v),
        slider("Vertical", -0.5, 0.5, "%", |l| l.y, |l, v| l.y = v),
        slider(
            "Rotation",
            -180.0,
            180.0,
            "°",
            |l| l.rotation,
            |l, v| l.rotation = v,
        ),
        slider("Opacity", 0.0, 1.0, "%", |l| l.opacity, |l, v| l.opacity = v),
        slider("Shadow", 0.0, 1.0, "%", |l| l.shadow, |l, v| l.shadow = v),
    ]);
    stack_aligned(Axis::Vertical, Alignment::Leading, Spacing::Medium, rows)
}
