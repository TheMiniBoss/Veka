//! Step 13: a curve editor. Drag the handles, drag a point from the palette onto the grid, zoom with
//! the wheel or a pinch, reorder the points in the list, and rest the pointer on a control for its
//! tooltip. Text and files dropped from other apps show under the grid.
//! `cargo run --example editeur_courbes` (same as `vk/editeur_courbes.vk`, and `examples/c/editeur_courbes.c`).

use veka::prelude::*;

/// A point of the curve, in the curve's coordinates (before the zoom).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pt {
    id: i64,
    x: f32,
    y: f32,
}

const KIND_POINT: &str = "veka/point";

/// The Bézier controls of the segment from `b` to `c` (Catmull-Rom, with `a` before and `d` after).
fn controls(a: Pt, b: Pt, c: Pt, d: Pt) -> (Point, Point) {
    (
        Point::new(b.x + (c.x - a.x) / 6.0, b.y + (c.y - a.y) / 6.0),
        Point::new(c.x - (d.x - b.x) / 6.0, c.y - (d.y - b.y) / 6.0),
    )
}

fn dessin(ctx: &mut GraphicsContext<'_>, size: Size, points: &[Pt], zoom: f32, choisi: Option<i64>) {
    let z = |p: Point| Point::new(p.x * zoom, p.y * zoom);
    let pas = 40.0 * zoom;
    let mut x = 0.0;
    while x <= size.width {
        ctx.stroke(
            Path::line(Point::new(x, 0.0), Point::new(x, size.height)),
            Token::Separator,
            1.0,
        );
        x += pas;
    }
    let mut y = 0.0;
    while y <= size.height {
        ctx.stroke(
            Path::line(Point::new(0.0, y), Point::new(size.width, y)),
            Token::Separator,
            1.0,
        );
        y += pas;
    }
    let n = points.len();
    let tirets = StrokeStyle::new(1.0).dash([3.0, 3.0], 0.0);
    for i in 0..n.saturating_sub(1) {
        let (a, b, c, d) = (
            points[i.saturating_sub(1)],
            points[i],
            points[i + 1],
            points[(i + 2).min(n - 1)],
        );
        let (c1, c2) = controls(a, b, c, d);
        let (pb, pc, c1, c2) = (z(Point::new(b.x, b.y)), z(Point::new(c.x, c.y)), z(c1), z(c2));
        let mut courbe = Path::new();
        courbe.move_to(pb).cubic_to(c1, c2, pc);
        ctx.stroke_with(courbe, Token::Blue, StrokeStyle::new(3.0).cap(LineCap::Round));
        ctx.stroke_with(Path::line(pb, c1), Token::Gray, tirets.clone());
        ctx.stroke_with(Path::line(pc, c2), Token::Gray, tirets.clone());
        ctx.fill(Path::circle(c1, 3.0), Token::Gray);
        ctx.fill(Path::circle(c2, 3.0), Token::Gray);
    }
    for p in points {
        let at = z(Point::new(p.x, p.y));
        let couleur = if Some(p.id) == choisi {
            Token::Orange
        } else {
            Token::Blue
        };
        ctx.fill(Path::circle(at, 7.0), couleur);
        ctx.stroke(Path::circle(at, 7.0), Color::White, 2.0);
    }
}

pub fn vue() -> impl View {
    let points = State::new(vec![
        Pt {
            id: 1,
            x: 40.0,
            y: 160.0,
        },
        Pt {
            id: 2,
            x: 140.0,
            y: 60.0,
        },
        Pt {
            id: 3,
            x: 260.0,
            y: 180.0,
        },
        Pt {
            id: 4,
            x: 360.0,
            y: 80.0,
        },
    ]);
    let prochain = State::new(5i64);
    let choisi = State::new(None::<i64>);
    let zoom = State::new(1.0f32);
    let zoom_debut = State::new(1.0f32);
    let cible = State::new(false);
    let message = State::new(String::from("Drop a point, a text or a file on the grid"));

    let liste = points.get();
    let palette = VStack![alignment: Alignment::Leading, spacing: 10;
        Text("Palette").font(Font::Headline),
        // A drawn dot: not every font has U+25CF.
        HStack![spacing: 6; Circle().fill(Token::Blue).frame(10, 10), Text("Point")]
            .padding(8)
            .background(Token::Fill)
            .draggable(Payload::new(KIND_POINT, "point"))
            .help("Drag onto the grid to add a point"),
        Text(format!("Zoom {} %", (zoom.get() * 100.0).round() as i32)),
        Button("Reset zoom", move || {
            zoom.set(1.0);
            zoom_debut.set(1.0);
        })
        .help("Back to 100 %"),
        Button("Clear", move || {
            points.set(Vec::new());
            choisi.set(None);
        })
        .help("Removes every point"),
        Text("Points").font(Font::Headline),
        List![ForEach(liste, |p: &Pt| Text(format!("#{}  {}, {}", p.id, p.x as i32, p.y as i32)).id(p.id))]
            .on_move(move |ids, autre, apres| {
                points.update(|v| {
                    let deplaces: Vec<Pt> = v.iter().copied().filter(|p| ids.contains(&Key::Int(p.id))).collect();
                    v.retain(|p| !ids.contains(&Key::Int(p.id)));
                    if let Some(i) = v.iter().position(|p| Key::Int(p.id) == autre) {
                        let at = if apres { i + 1 } else { i };
                        v.splice(at..at, deplaces);
                    }
                });
            })
            .frame_height(180)
            .help("Drag a row to change the order of the points"),
    ]
    .frame_width(180);

    let (z, sel) = (zoom.get(), choisi.get());
    let grille = Canvas(move |ctx, size| points.with(|v| dessin(ctx, size, v, z, sel)))
        .frame_flex(
            Flex::new().min(320).max(f32::INFINITY),
            Flex::new().min(320).max(f32::INFINITY),
        )
        .background(if cible.get() {
            Token::Selection
        } else {
            Token::Fill
        })
        .gesture(
            DragGesture::new()
                .minimum_distance(0.0)
                .on_changed(move |v| {
                    let z = zoom.get();
                    if choisi.get().is_none() {
                        let s = v.start_location;
                        let proche = points.with(|v| {
                            v.iter()
                                .find(|p| (p.x * z - s.x).hypot(p.y * z - s.y) < 12.0)
                                .map(|p| p.id)
                        });
                        choisi.set(proche);
                    }
                    if let Some(id) = choisi.get() {
                        let at = v.location;
                        points.update(|v| {
                            if let Some(p) = v.iter_mut().find(|p| p.id == id) {
                                p.x = at.x / z;
                                p.y = at.y / z;
                            }
                        });
                    }
                })
                .on_ended(move |_| choisi.set(None)),
        )
        .simultaneous_gesture(
            MagnifyGesture::new()
                .on_changed(move |m| zoom.set((zoom_debut.get() * m.magnification).clamp(0.25, 4.0)))
                .on_ended(move |_| zoom_debut.set(zoom.get())),
        )
        .on_scroll_wheel(move |w| {
            let z = (zoom.get() * (1.0 - w.delta.y / 200.0)).clamp(0.25, 4.0);
            zoom.set(z);
            zoom_debut.set(z);
        })
        .drop_destination_targeted(
            &[KIND_POINT, TEXT_KIND, FILE_KIND],
            move |items, at| {
                let Some(first) = items.first() else { return };
                if &*first.kind == KIND_POINT {
                    let z = zoom.get();
                    let id = prochain.get();
                    points.update(|v| {
                        v.push(Pt {
                            id,
                            x: at.x / z,
                            y: at.y / z,
                        })
                    });
                    prochain.set(id + 1);
                } else {
                    message.set(format!("Dropped: {}", first.as_text().unwrap_or("?")));
                }
            },
            move |t| cible.set(t),
        )
        .help("Drag a handle to move it; wheel or pinch to zoom");

    HStack![spacing: 16;
        palette,
        VStack![alignment: Alignment::Leading, spacing: 8;
            grille,
            Text(message.get()).foreground(Token::Gray),
        ],
    ]
    .padding(16)
}

#[allow(dead_code)]
fn main() {
    let fenetre = Window::new("Curve editor").size(Size::new(900.0, 600.0));
    if let Err(e) = App::new().window_with(fenetre, vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
