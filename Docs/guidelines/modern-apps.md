# Modern apps

An app can follow every other rule and still look ten years old: a title, a row of buttons, three gray boxes, a table with Edit and Delete on each line. That is the shape of a form from 2010. This page says what an app of today does instead, with complete screens to copy. Read it before writing the first screen, and start from one of them.

| The app | Start from |
| --- | --- |
| Personal, about one figure or one moment: money, health, music, weather | [Immersive](#immersive) |
| Several things to follow at once: a dashboard, a project, a home | [Bento](#bento) |
| One task or one question: notes, a timer, a tool, an assistant | [Quiet](#quiet) |
| Places to browse, with a list and a detail: files, mail, settings | `NavigationSplitView`, with the hierarchy and the rows of this page |

Change the words, the colors and what dominates, so that two apps don't look the same. Keep the structure.

### VG-MODERN-01 (should) Decide what dominates before placing anything.

Write in one sentence what people open the screen to know or to do. That sentence, or its figure, is the hero: four to eight times larger than the text around it (`.font(size: 72)` to `112`), in `.semibold`, with empty space around it. Everything else is quiet beside it. A header with the app's name and “Welcome” says nothing: leave it out.

Say what a figure means rather than listing figures: “€42 a day until Friday” is worth more than Total, Budget and Remaining side by side.

### VG-MODERN-02 (should) Give the window a depth and one strong surface.

Never leave content on the bare white or black window. Choose one: a full `MeshGradient` behind everything (Immersive), a tinted page with lighter tiles (Bento), or a warm neutral page with one word in color (Quiet). Give each color its light and its dark value in a theme. One surface is vivid, the hero; the others are calm. Tiles have corners of 24 to 32 points and a margin of `.xl`, controls keep their capsule.

### VG-MODERN-03 (should) Make the row itself the button.

A click on a row opens it. Its other actions go in `.contextMenu`, in a **…** `Menu`, or in the bar of what is selected (VG-PRINCIPLE-08). Edit and Delete repeated on every line are the first sign of a dated app. Give a row a colored symbol in a circle, a name in `.medium` weight, one quiet line under it, and its value on the trailing side.

### VG-MODERN-04 (should) Show one action, not a wall of buttons.

One prominent button, named after what it does. Two others beside it at most. Refresh is automatic, Settings is in the app menu or at the bottom of the navigation, Export is in a menu. Open the fields to add something when people ask for it, in a sheet, or take a sentence in one field; don't leave an empty form at the top of the screen.

### VG-MODERN-05 (should) Separate with space and tiles, not with lines.

Use `.large` between rows and `.xl` or `.xxl` between groups. A `Divider` under every row, or between every part of a screen, draws a table where there is none.

### VG-MODERN-06 (should) Lay groups on matter or on a color of the theme, never on flat gray.

`.material(.panel(cornerRadius: 24))` over a colored backdrop, a tile color of the theme on a tinted page. `.background(.gray.opacity(0.2))` with square corners is the look of a disabled control.

### VG-MODERN-07 (should) Let navigation and actions float over the content.

Put the places of the app in a capsule of matter, at the bottom (Immersive) or on the leading side (Bento), with symbols that have a `.help`. The content runs under it to the edges of the window. Avoid a full-width bar with a line under it, a status bar that says “Ready”, and a title that repeats the window's.

### VG-MODERN-08 (should) Look at the screen before saying it is done.

Render it, in light and in dark, at the size of the window (`render_vk` with `veka mcp`, or run the app and take a picture). Squint: one thing should stand out, and the rest should read as groups. Ask whether it could be a screenshot of an app released this year. If it looks like a form, go back to VG-MODERN-01 instead of adjusting margins.

## Immersive

```vk
theme Immersive {
    Tint: #0A78FF / #3D9BFF
    Backdrop: MeshGradient(3, 3, [#BFE0FF, #D8E9FF, #E9E4FF, #A9F0E4, #EAF6FF, #FFE3EC, #F3FBFF, #F7F8FC, #FFF3E6]) / MeshGradient(3, 3, [#0A2A6B, #14194A, #3A1857, #045E66, #0B1330, #40163F, #061020, #080B18, #120C1E])
    Food: #E87400 / #FF9F0A
    Travel: #0A78FF / #3D9BFF
    Leisure: #A23BE0 / #BF5AF2
}

view App {
    @State var place = "home"
    @State var days = [0.35, 0.6, 0.25, 0.9, 0.45, 0.7, 0.3, 0.55, 0.8, 0.4, 0.2, 0.65, 0.5, 1.0]
    @State var expenses = [
        { id: 1, name: "Groceries", day: "Today, 18:42", price: "€54.20", symbol: "cart", color: .Food },
        { id: 2, name: "Train to Lyon", day: "Yesterday", price: "€32.00", symbol: "tram", color: .Travel },
        { id: 3, name: "Cinema", day: "Saturday", price: "€11.50", symbol: "film", color: .Leisure }
    ]

    ZStack {
        Rectangle().fill(.Backdrop)
        VStack(spacing: .xxl) {
            HStack {
                Text("December").font(.headline)
                Spacer()
                Button("Search", systemImage: "magnifyingglass") {}
                    .labelStyle(.iconOnly)
                    .help("Search")
            }
            Spacer()
            VStack(spacing: .xs) {
                Text("Left this month").foregroundStyle(.Foreground.secondary)
                Text("€298").font(size: 112).fontWeight(.semibold)
                Text("€42 a day until Friday").font(.title3).foregroundStyle(.Foreground.secondary)
            }
            HStack(alignment: .bottom, spacing: .small) {
                ForEach(0..<days.count) { i in
                    Capsule()
                        .fill(i == days.count - 1 ? .Tint : .Foreground.quaternary)
                        .frame(width: 22, height: 96 * days[i])
                }
            }
            .accessibilityLabel("Spending of the last 14 days")
            HStack(spacing: .medium) {
                ForEach(expenses) { e in
                    ExpenseCard(expense: e)
                }
            }
            .frame(maxWidth: 820)
            Spacer()
            HStack(spacing: .small) {
                HStack(spacing: .xs) {
                    ForEach([["home", "house"], ["trends", "chart.pie"], ["calendar", "calendar"]]) { p in
                        Button(p[0], systemImage: p[1]) { place = p[0] }
                            .labelStyle(.iconOnly)
                            .buttonStyle(.borderless)
                            .tint(place == p[0] ? .Tint : .Foreground)
                            .help(p[0])
                    }
                }
                .padding(.xs)
                .material(.panel(shape: .capsule))
                Button("Add expense", systemImage: "plus", role: .primary) {}
                    .controlSize(.large)
            }
        }
        .padding(.xl)
    }
    .theme(Immersive)
}

view ExpenseCard {
    @Param var expense

    VStack(alignment: .leading, spacing: .large) {
        HStack {
            SystemImage(expense.symbol)
                .font(.title3)
                .foregroundStyle(.white)
                .frame(width: 40, height: 40)
                .background(expense.color, shape: .circle)
            Spacer()
            Text(expense.price).font(.title3).fontWeight(.semibold)
        }
        VStack(alignment: .leading, spacing: .xxs) {
            Text(expense.name).fontWeight(.medium)
            Text(expense.day).font(.footnote).foregroundStyle(.Foreground.secondary)
        }
    }
    .padding(.large)
    .frame(maxWidth: .infinity)
    .material(.panel(cornerRadius: 24, elastic: true))
    .onTapGesture {}
    .contextMenu {
        Button("Edit") {}
        Button("Delete", role: .destructive) {}
    }
}
```

## Bento

```vk
theme Bento {
    Tint: #0A78FF / #3D9BFF
    Page: #EFF1F6 / #0B0C10
    Tile: #FFFFFF / #17191F
    Hero: MeshGradient(3, 2, [#0A5CFF, #1E90FF, #12B4FF, #3B2BD9, #0A78FF, #00D8D0]) / MeshGradient(3, 2, [#0A4AD0, #1670E0, #0E8FD0, #2E20B0, #0A60D8, #00A8A0])
    OnHero: #FFFFFF / #FFFFFF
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
                .background(.Hero)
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
                .background(.Tile)
                .cornerRadius(32)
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
                .background(.Tile)
                .cornerRadius(32)
                VStack(alignment: .leading, spacing: .small) {
                    SystemImage("sparkles").font(.title3)
                    Spacer()
                    Text("You spend 30% less on eating out than in November.").font(.title3).fontWeight(.medium)
                }
                .foregroundStyle(.OnInsight)
                .padding(.xl)
                .frame(width: 280, maxHeight: .infinity, alignment: .leading)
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
            .foregroundStyle(.white)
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

use veka::prelude::*;

const PAGE: &str = "App.Page";
const TILE: &str = "App.Tile";
const HERO: &str = "App.Hero";

fn theme() -> Theme {
    let hero = |colors: [u32; 6]| MeshGradient::grid(3, 2, colors.map(Color::hex));
    Theme::new("App")
        .color(Token::Tint, Color::hex(0x0A78FF), Color::hex(0x3D9BFF))
        .color(Token::custom(PAGE), Color::hex(0xEFF1F6), Color::hex(0x0B0C10))
        .color(Token::custom(TILE), Color::hex(0xFFFFFF), Color::hex(0x17191F))
        .color(
            Token::custom(HERO),
            hero([0x0A5CFF, 0x1E90FF, 0x12B4FF, 0x3B2BD9, 0x0A78FF, 0x00D8D0]),
            hero([0x0A4AD0, 0x1670E0, 0x0E8FD0, 0x2E20B0, 0x0A60D8, 0x00A8A0]),
        )
}

/// A tile: its own color, a wide margin and wide corners. No border and no line.
fn tile(content: impl View, color: &'static str) -> Element {
    content
        .into_element()
        .padding(Spacing::Xl)
        .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY))
        .frame_alignment(Alignment2D::TOP_LEADING)
        .background(Token::custom(color))
        .corner_radius(32.0)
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
    tile(content, HERO)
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
    VStack![spacing: Spacing::Large; hero(), tile(latest, TILE)]
        .padding(Spacing::Large)
        .background(Token::custom(PAGE))
        .theme(theme())
}

fn main() {
    App::new().window("Expenses", app).run().unwrap();
}
```
