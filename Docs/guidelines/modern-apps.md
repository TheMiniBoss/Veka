# Modern apps

An app can follow every other rule and still look ten years old: a title, a row of buttons, three gray boxes, a table with Edit and Delete on each line. That is the shape of a form from 2010. This page says what an app of today does instead, with complete screens to copy. Read it before writing the first screen, and start from one of them.

| The app | Start from |
| --- | --- |
| Personal, about one figure or one moment: money, health, music, weather | [Immersive](#immersive) |
| Several things to follow at once: a dashboard, a project, a home | [Bento](#bento) |
| One task or one question: notes, a timer, a tool, an assistant | [Quiet](#quiet) |
| Places to browse, with a list and a detail: files, mail, settings | `NavigationSplitView`, with the hierarchy and the rows of this page |

The kind of app decides the structure, the colors and what dominates: a game's launcher, a bank and a notes app don't look the same. The matter doesn't change: every one is made of Abstract Waves (VG-MODERN-09).

### VG-MODERN-09 (must) Make every surface of Abstract Waves, unless another look is asked for.

Abstract Waves is what makes an app a Veka app, whatever its style. It is the default: don't ask, use it. The controls already have it. Lay panels, tiles, cards and navigation on `.material(.panel(cornerRadius: 24))`, still and neutral, and give the hero and the one main action the colored waves, `.material(.abstractWaves(chroma: .always))`. Keep text above the waves, never behind them: in a `.background { … }`, or before them in a `ZStack`.

Only the person who asks for the app can choose something else: flat, or the glass of the `veka/glass` plugin. Then say it once in the project, in `veka.toml`: `[design]` and `allow = ["VG-MODERN-09"]`.

### VG-MODERN-01 (should) Decide what dominates before placing anything.

Write in one sentence what people open the screen to know or to do. That sentence, or its figure, is the hero: four to eight times larger than the text around it (`.font(size: 72)` to `112`), in `.semibold`, with empty space around it. Everything else is quiet beside it. A header with the app's name and “Welcome” says nothing: leave it out.

Say what a figure means rather than listing figures: “€42 a day until Friday” is worth more than Total, Budget and Remaining side by side.

### VG-MODERN-02 (should) Give the window a depth and one strong surface.

Never leave content on the bare white or black window. Choose one: a full, vivid `MeshGradient` behind everything (Immersive), a tinted page with tiles (Bento), or a warm neutral page with one word in color (Quiet). Give each color its light and its dark value in a theme. One surface is vivid, the hero; the others are calm. Tiles have corners of 24 to 32 points and a margin of `.xl`, controls keep their capsule.

Give the hero a volume that means something: the level of a liquid for what is left, a dial for the time, a stack for what waits. Light comes from the top, an edge is thin and bright, and a glow has the color of its object. A hard white oval on a ball, or a thick bevel, is the gloss of 2007.

### VG-MODERN-03 (should) Make the row itself the button.

A click on a row opens it. Its other actions go in `.contextMenu`, in a **…** `Menu`, or in the bar of what is selected (VG-PRINCIPLE-08). Edit and Delete repeated on every line are the first sign of a dated app. Give a row a colored symbol in a circle, a name in `.medium` weight, one quiet line under it, and its value on the trailing side.

### VG-MODERN-04 (should) Show one action, not a wall of buttons.

One prominent button, named after what it does. Two others beside it at most. Refresh is automatic, Settings is in the app menu or at the bottom of the navigation, Export is in a menu. Open the fields to add something when people ask for it, in a sheet, or take a sentence in one field; don't leave an empty form at the top of the screen.

### VG-MODERN-05 (should) Separate with space and tiles, not with lines.

Use `.large` between rows and `.xl` or `.xxl` between groups. A `Divider` under every row, or between every part of a screen, draws a table where there is none.

### VG-MODERN-06 (should) Lay groups on matter or on a color of the theme, never on flat gray.

`.material(.panel(cornerRadius: 24))`, over a backdrop or a page of the theme. A color of the theme can go behind the panel of one tile. `.background(.gray.opacity(0.2))` with square corners is the look of a disabled control.

### VG-MODERN-07 (should) Let navigation and actions float over the content.

Put the places of the app in a capsule of matter, at the bottom (Immersive) or on the leading side (Bento), with symbols that have a `.help`. The content runs under it to the edges of the window. Avoid a full-width bar with a line under it, a status bar that says “Ready”, and a title that repeats the window's.

### VG-MODERN-08 (should) Look at the screen before saying it is done.

Render it, in light and in dark, at the size of the window and at 800 × 600, the window of a new project: nothing may cover the sidebar or leave the edges (`render_vk` with `veka mcp`, or run the app and take a picture). Squint: one thing should stand out, and the rest should read as groups. Ask whether it could be a screenshot of an app released this year. If it looks like a form, go back to VG-MODERN-01 instead of adjusting margins.

## Immersive

```vk
theme Immersive {
    Tint: #5CC8FF / #5CC8FF
    Backdrop: MeshGradient(3, 3, [#4C7BFF, #5A4BF0, #A24BE8, #22B8F0, #3F5BF2, #C44FD8, #19D3C5, #3A6CF0, #7A45E6]) / MeshGradient(3, 3, [#1B2C8F, #241A78, #4B1A78, #0A5C92, #1A2170, #5A1C70, #08605F, #141C58, #2A1458])
    Ink: #FFFFFF / #FFFFFF
    Vessel: #FFFFFF24 / #FFFFFF14
    Clear: #FFFFFF00 / #FFFFFF00
    Picked: #FFFFFF38 / #FFFFFF2E
    QuietInk: #FFFFFFC4 / #FFFFFFB0
}

view App {
    @State var place = "Budget"
    let places = [
        { name: "Budget", symbol: "drop", top: #63E6FF, bottom: #0A6CFF },
        { name: "Trends", symbol: "chart.pie", top: #FFB36B, bottom: #FF5A5F },
        { name: "Calendar", symbol: "calendar", top: #FF9AD5, bottom: #C63BE8 },
        { name: "Goals", symbol: "star", top: #FFE27A, bottom: #FF9500 }
    ]
    let expenses = [
        { id: 1, name: "Groceries", price: "€54", symbol: "cart", top: #FFC56B, bottom: #FF7A1A },
        { id: 2, name: "Train to Lyon", price: "€32", symbol: "tram", top: #7BE0FF, bottom: #1677FF },
        { id: 3, name: "Cinema", price: "€11", symbol: "film", top: #F3A2FF, bottom: #9B3BF0 }
    ]

    ZStack {
        Rectangle().fill(.Backdrop)
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: .xs) {
                ForEach(places) { p in
                    Button {
                        place = p.name
                    } label: {
                        HStack(spacing: .medium) {
                            Gem(symbol: p.symbol, top: p.top, bottom: p.bottom, side: 30)
                            Text(p.name).fontWeight(.medium)
                            Spacer()
                        }
                        .foregroundStyle(.Ink)
                        .padding(.small)
                        .background(place == p.name ? .Picked : .Clear)
                        .cornerRadius(.large)
                    }
                    .buttonStyle(.plain)
                }
                Spacer()
            }
            .padding(.medium)
            .frame(width: 208, maxHeight: .infinity)
            .material(.panel(cornerRadius: 26))
            .padding(.medium)
            VStack(spacing: .large) {
                Spacer()
                Orb(value: "€298", share: 0.75)
                VStack(spacing: .xs) {
                    Text("€42 a day until Friday").font(.largeTitle).fontWeight(.semibold)
                    Text("You have spent €101 of €400 in December.").font(.title3).foregroundStyle(.QuietInk)
                }
                HStack(spacing: .medium) {
                    ForEach(expenses) { e in
                        HStack(spacing: .medium) {
                            Gem(symbol: e.symbol, top: e.top, bottom: e.bottom, side: 44)
                            VStack(alignment: .leading, spacing: .xxs) {
                                Text(e.price).font(.title3).fontWeight(.semibold)
                                Text(e.name).font(.footnote).foregroundStyle(.QuietInk)
                            }
                            Spacer()
                        }
                        .padding(.medium)
                        .frame(maxWidth: 212)
                        .material(.panel(cornerRadius: 24, elastic: true))
                        .onTapGesture {}
                        .contextMenu {
                            Button("Edit") {}
                            Button("Delete", role: .destructive) {}
                        }
                    }
                }
                Spacer()
                RoundButton(title: "Add")
                    .on(press) {}
            }
            .padding(.large)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        // The backdrop is vivid in both appearances: what lies on it is always light on dark.
        .foregroundStyle(.Ink)
        .colorScheme(.dark)
    }
    .theme(Immersive)
}

// A symbol with volume: light from the top, a thin bright edge, a soft shadow of its own color.
view Gem {
    @Param var symbol
    @Param var top
    @Param var bottom
    @Param var side = 44.0

    ZStack {
        RoundedRectangle(cornerRadius: side * 0.3).fill(LinearGradient(colors: [top, bottom], from: .topLeading, to: .bottomTrailing))
        RoundedRectangle(cornerRadius: side * 0.3).stroke(LinearGradient(colors: [#FFFFFFB0, #FFFFFF10], from: .top, to: .bottom), lineWidth: 1)
        SystemImage(symbol).font(size: side * 0.5).foregroundStyle(.white)
    }
    .frame(width: side, height: side)
    .background {
        Circle().fill(RadialGradient([bottom.opacity(0.6), bottom.opacity(0.2), bottom.opacity(0)], side * 0.8)).frame(width: side * 1.6, height: side * 1.6).offset(y: side * 0.14)
    }
}

// What is left, as a liquid of Abstract Waves in a ball: its level is the share. It bends under a press.
view Orb {
    @Param var value: String
    @Param var share = 0.5

    ZStack {
        VStack(spacing: 0) {
            Spacer()
            Rectangle()
                .fill(LinearGradient(colors: [#4FE3FF, #1F8BFF, #4B3BF0], from: .top, to: .bottom))
                .frame(height: 264 * share)
        }
        Circle()
            .fill(.Clear)
            .material(.abstractWaves(shape: .circle, chroma: .always))
        Text(value).font(size: 84).fontWeight(.semibold)
    }
    .frame(width: 264, height: 264)
    .background(.Vessel)
    .cornerRadius(132)
    .background {
        Circle()
            .fill(RadialGradient([#39C8FF80, #39C8FF38, #39C8FF10, #39C8FF00], 230))
            .frame(width: 460, height: 460)
    }
}

// The one main action: large, round and lit.
view RoundButton {
    @Param var title: String
    @Event press

    Button {
        emit press
    } label: {
        Text(title)
            .font(.headline)
            .foregroundStyle(.Ink)
            .frame(width: 88, height: 88)
            .material(.abstractWaves(shape: .circle, chroma: .always, elastic: true))
            .background(LinearGradient(colors: [#49D6FF, #1468FF], from: .top, to: .bottom), shape: .circle)
    }
    .buttonStyle(.plain)
    .background {
        Circle()
            .fill(RadialGradient([#33B8FFA0, #33B8FF60, #33B8FF14, #33B8FF00], 80))
            .frame(width: 160, height: 160)
    }
}
```

## Bento

```vk
theme Bento {
    Tint: #0A78FF / #3D9BFF
    Page: #EFF1F6 / #0B0C10
    Hero: MeshGradient(3, 2, [#0A5CFF, #1E90FF, #12B4FF, #3B2BD9, #0A78FF, #00D8D0]) / MeshGradient(3, 2, [#0A4AD0, #1670E0, #0E8FD0, #2E20B0, #0A60D8, #00A8A0])
    OnHero: #FFFFFF / #FFFFFF
    Clear: #FFFFFF00 / #FFFFFF00
    Insight: #C9F5E3 / #0E3328
    OnInsight: #0B5C43 / #7BE8C0
    Food: #E87400 / #FF9F0A
    Travel: #0A78FF / #3D9BFF
    Leisure: #A23BE0 / #BF5AF2
}

view App {
    @State var place = "Home"
    @State var week = [0.3, 0.55, 0.2, 0.85, 0.45, 1.0, 0.35]
    @State var expenses = [
        { id: 1, name: "Groceries", day: "Today", price: "€54.20", symbol: "cart", color: .Food },
        { id: 2, name: "Train to Lyon", day: "Yesterday", price: "€32.00", symbol: "tram", color: .Travel },
        { id: 3, name: "Cinema", day: "Saturday", price: "€11.50", symbol: "film", color: .Leisure },
        { id: 4, name: "Coffee", day: "Friday", price: "€3.80", symbol: "cup.and.saucer", color: .Food }
    ]
    let days = ["M", "T", "W", "T", "F", "S", "S"]

    HStack(spacing: .large) {
        VStack(spacing: .small) {
            ForEach([["Home", "house"], ["Trends", "chart.pie"], ["Calendar", "calendar"]]) { p in
                Button(p[0], systemImage: p[1]) { place = p[0] }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.borderless)
                    .tint(place == p[0] ? .Tint : .Foreground)
                    .help(p[0])
            }
            Spacer()
            Button("Settings", systemImage: "gearshape") {}
                .labelStyle(.iconOnly)
                .buttonStyle(.borderless)
                .tint(.Foreground)
                .help("Settings")
        }
        .padding(horizontal: .small, vertical: .large)
        .material(.panel(shape: .capsule))
        VStack(spacing: .large) {
            HStack(spacing: .large) {
                VStack(alignment: .leading, spacing: .xs) {
                    HStack {
                        Text("Left in December")
                        Spacer()
                        Button("Add expense", systemImage: "plus") {}
                    }
                    Spacer()
                    Text("€298.50").font(size: 76).fontWeight(.semibold)
                    Text("€42 a day until Friday").font(.title3)
                }
                .foregroundStyle(.OnHero)
                .padding(.xl)
                .frame(maxWidth: .infinity, height: 280)
                .background {
                    Rectangle().fill(.Hero)
                    Rectangle().fill(.Clear).material(.abstractWaves(cornerRadius: 32, chroma: .always))
                }
                .cornerRadius(32)
                VStack(alignment: .leading, spacing: .small) {
                    Text("This week").foregroundStyle(.Foreground.secondary)
                    Text("€101").font(.largeTitle).fontWeight(.semibold)
                    Spacer()
                    HStack(alignment: .bottom, spacing: .small) {
                        ForEach(0..<7) { i in
                            VStack(spacing: .xs) {
                                Capsule()
                                    .fill(i == 5 ? .Tint : .Foreground.quaternary)
                                    .frame(width: 20, height: 110 * week[i])
                                Text(days[i]).font(.footnote).foregroundStyle(.Foreground.secondary)
                            }
                        }
                    }
                }
                .padding(.xl)
                .frame(width: 280, height: 280, alignment: .leading)
                .material(.panel(cornerRadius: 32))
            }
            HStack(spacing: .large) {
                VStack(alignment: .leading, spacing: .large) {
                    ForEach(expenses) { e in
                        ExpenseRow(expense: e)
                    }
                    Spacer()
                }
                .padding(.xl)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .material(.panel(cornerRadius: 32))
                VStack(alignment: .leading, spacing: .small) {
                    SystemImage("sparkles").font(.title3)
                    Spacer()
                    Text("You spend 30% less on eating out than in November.").font(.title3).fontWeight(.medium)
                }
                .foregroundStyle(.OnInsight)
                .padding(.xl)
                .frame(width: 280, maxHeight: .infinity, alignment: .leading)
                .material(.panel(cornerRadius: 32))
                .background(.Insight)
                .cornerRadius(32)
            }
        }
    }
    .padding(.large)
    .background(.Page)
    .theme(Bento)
}

view ExpenseRow {
    @Param var expense

    HStack(spacing: .medium) {
        SystemImage(expense.symbol)
            .foregroundStyle(.OnHero)
            .frame(width: 40, height: 40)
            .background(expense.color, shape: .circle)
        VStack(alignment: .leading, spacing: .xxs) {
            Text(expense.name).fontWeight(.medium)
            Text(expense.day).font(.footnote).foregroundStyle(.Foreground.secondary)
        }
        Spacer()
        Text(expense.price).fontWeight(.medium)
    }
    .onTapGesture {}
    .contextMenu {
        Button("Edit") {}
        Button("Delete", role: .destructive) {}
    }
}
```

## Quiet

```vk
theme Quiet {
    Tint: #0A78FF / #3D9BFF
    Page: #FBFBFA / #0E0E10
    Key: LinearGradient(colors: [#0A5CFF, #00B8C8], from: .leading, to: .trailing) / LinearGradient(colors: [#3D9BFF, #3DE0DC], from: .leading, to: .trailing)
}

view App {
    @State var entry = ""
    @State var expenses = [
        { id: 1, name: "Groceries", day: "Today", price: "€54", symbol: "cart" },
        { id: 2, name: "Train to Lyon", day: "Yesterday", price: "€32", symbol: "tram" },
        { id: 3, name: "Cinema", day: "Saturday", price: "€11", symbol: "film" }
    ]

    VStack(alignment: .leading, spacing: .xxl) {
        Spacer()
        VStack(alignment: .leading, spacing: 0) {
            Text("You can spend").foregroundStyle(.Foreground.secondary)
            Text("€42 a day").foregroundStyle(.Key)
            Text("until Friday.").foregroundStyle(.Foreground.secondary)
        }
        .font(size: 72)
        .fontWeight(.semibold)
        VStack(spacing: .large) {
            ForEach(expenses) { e in
                HStack(spacing: .large) {
                    SystemImage(e.symbol).foregroundStyle(.Foreground.secondary).frame(width: 28)
                    Text(e.name)
                    Text(e.day).foregroundStyle(.Foreground.secondary)
                    Spacer()
                    Text(e.price).fontWeight(.medium)
                }
                .font(.title3)
                .onTapGesture {}
                .contextMenu {
                    Button("Edit") {}
                    Button("Delete", role: .destructive) {}
                }
            }
        }
        Spacer()
        HStack(spacing: .medium) {
            SystemImage("sparkles").font(.title3).foregroundStyle(.Tint)
            TextField("Coffee with Sam, 3.80", text: $entry)
                .textFieldStyle(.plain)
            Button("Add", systemImage: "arrow.up", role: .primary) { entry = "" }
                .labelStyle(.iconOnly)
                .help("Add")
                .disabled(entry == "")
        }
        .padding(horizontal: .xl, vertical: .medium)
        .material(.panel(shape: .capsule))
    }
    .frame(maxWidth: 860, maxHeight: .infinity)
    .padding(.xxl)
    .frame(maxWidth: .infinity, maxHeight: .infinity)
    .background(.Page)
    .theme(Quiet)
}
```

## In Rust

The same ideas with `veka::prelude::*`: a theme with a light and a dark value for each color, one tile that dominates, rows that are buttons.

```rust
//! A modern screen: a mosaic of tiles where one thing dominates. `cargo run --example modern_app`

use veka::graphics::CornerRadii;
use veka::prelude::*;

const PAGE: &str = "App.Page";
const HERO: &str = "App.Hero";

fn theme() -> Theme {
    let hero = |colors: [u32; 6]| MeshGradient::grid(3, 2, colors.map(Color::hex));
    Theme::new("App")
        .color(Token::Tint, Color::hex(0x0A78FF), Color::hex(0x3D9BFF))
        .color(Token::custom(PAGE), Color::hex(0xEFF1F6), Color::hex(0x0B0C10))
        .color(
            Token::custom(HERO),
            hero([0x0A5CFF, 0x1E90FF, 0x12B4FF, 0x3B2BD9, 0x0A78FF, 0x00D8D0]),
            hero([0x0A4AD0, 0x1670E0, 0x0E8FD0, 0x2E20B0, 0x0A60D8, 0x00A8A0]),
        )
}

/// A tile of Abstract Waves, still and neutral, with a wide margin and wide corners. No border and no line.
fn tile(content: impl View) -> Element {
    fill(content.into_element().padding(Spacing::Xl)).material(Material::panel().shape(corners()))
}

fn corners() -> Shape {
    Shape::RoundedRectangle(CornerRadii::all(32.0))
}

fn fill(content: Element) -> Element {
    content
        .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY))
        .frame_alignment(Alignment2D::TOP_LEADING)
}

/// The one thing people came to see, far larger than the rest.
fn hero() -> Element {
    let content = VStack![alignment: Alignment::Leading, spacing: Spacing::Xs;
        HStack![
            Text("Left in December"),
            Spacer(),
            ButtonWith(Label("Add expense", "plus"), || {}),
        ],
        Spacer(),
        Text("€298.50").font(Font::System { size: 76.0, weight: Weight::SemiBold }),
        Text("€42 a day until Friday").font(Font::Title3),
    ]
    .foreground(Color::White);
    // The strong surface of the screen: colored waves over a gradient, behind the content.
    let waves = Rectangle()
        .fill(Color::Clear)
        .material(Material::abstract_waves().shape(corners()).chroma(Chroma::Always));
    fill(content.padding(Spacing::Xl))
        .background_view(ZStack![Rectangle().fill(Token::custom(HERO)), waves])
        .corner_radius(32.0)
}

/// A row is a button itself: its actions are in its context menu, not beside it.
fn row(symbol: &str, name: &str, day: &str, price: &str) -> Element {
    HStack![spacing: Spacing::Medium;
        SystemImage(symbol)
            .foreground(Color::White)
            .frame(40, 40)
            .background_shape(Token::Tint, Shape::Circle),
        VStack![alignment: Alignment::Leading, spacing: Spacing::Xxs;
            Text(name).font_weight(Weight::Medium),
            Text(day).font(Font::Footnote).foreground(Token::Foreground.secondary()),
        ],
        Spacer(),
        Text(price).font_weight(Weight::Medium),
    ]
    .on_tap(|| {})
    .context_menu(vec![Button("Edit", || {}), Button("Delete", || {})])
}

pub fn app() -> impl View {
    let latest = VStack![spacing: Spacing::Large;
        row("cart", "Groceries", "Today", "€54.20"),
        row("tram", "Train to Lyon", "Yesterday", "€32.00"),
        row("film", "Cinema", "Saturday", "€11.50"),
        Spacer(),
    ];
    VStack![spacing: Spacing::Large; hero(), tile(latest)]
        .padding(Spacing::Large)
        .background(Token::custom(PAGE))
        .theme(theme())
}

fn main() {
    App::new().window("Expenses", app).run().unwrap();
}
```
