//! Resolution-independent heraldry. All colors come from the active palette.
use super::*;
use egui::{vec2, Pos2, Shape, Stroke};

pub(crate) fn wordmark(ui: &mut egui::Ui, pal: Palette) {
    let (r, response) = ui.allocate_exact_size(vec2(104., 66.), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "EQL Helper"));
    let p = ui.painter();
    let at = |x, y| r.left_top() + vec2(x, y);
    let gold = pal.item;
    let line = |a, b, w| {
        p.line_segment([a, b], Stroke::new(w, gold));
    };
    let facet = |points: &[Pos2], color| {
        p.add(Shape::convex_polygon(points.to_vec(), color, Stroke::NONE));
    };
    // Chisel-cut E and L, with a shared baseline.
    for x in [9., 78.] {
        line(at(x, 9.), at(x, 42.), 4.5_f32);
        line(at(x - 6., 9.), at(x + 7., 9.), 1.6);
        line(at(x - 6., 42.), at(x + 18., 42.), 2.2);
        facet(
            &[at(x + 10., 43.), at(x + 20., 34.), at(x + 18., 43.)],
            gold,
        );
        facet(&[at(x - 6., 9.), at(x, 9.), at(x, 15.)], gold);
        facet(&[at(x - 6., 42.), at(x, 36.), at(x, 42.)], gold);
    }
    line(at(10., 9.), at(27., 9.), 2.2);
    facet(&[at(20., 8.), at(28., 8.), at(29., 16.)], gold);
    line(at(10., 25.), at(24., 25.), 2.);
    line(at(24., 21.), at(24., 29.), 1.6);
    let center = at(51., 25.);
    p.add(Shape::ellipse_stroke(
        center,
        vec2(15.5, 17.5),
        Stroke::new(2.2_f32, gold),
    ));
    for sign in [-1., 1.] {
        let pts = (0..=16)
            .map(|i| {
                let a = (i as f32 - 8.) * 0.15;
                center + vec2(sign * 14. * a.cos(), 16.5 * a.sin())
            })
            .collect();
        p.add(Shape::line(pts, Stroke::new(2.8_f32, gold)));
    }
    facet(
        &[at(45., 34.), at(53., 34.), at(73., 49.), at(62., 45.)],
        gold,
    );
    // Compass rose in the counter of the Q.
    for sign in [-1., 1.] {
        facet(
            &[at(48., 24.), at(51., 24. + 10. * sign), at(54., 24.)],
            pal.accent,
        );
        facet(
            &[at(51., 21.), at(51. + 9. * sign, 24.), at(51., 27.)],
            pal.accent,
        );
    }
    p.circle_filled(at(51., 24.), 1.6, pal.header_bg);
    for (i, c) in "HELPER".chars().enumerate() {
        p.text(
            at(17. + 14. * i as f32, 58.),
            egui::Align2::CENTER_CENTER,
            c,
            egui::FontId::proportional(13.),
            pal.quest,
        );
    }
    for x in [4., 100.] {
        facet(
            &[at(x - 2., 58.), at(x, 55.), at(x + 2., 58.), at(x, 61.)],
            gold,
        );
    }
}

pub(crate) fn emblem(
    p: &egui::Painter,
    center: Pos2,
    section: Section,
    ink: Color32,
    detail: Color32,
) {
    let at = |x, y| center + vec2(x, y);
    let stroke = Stroke::new(1.5_f32, ink);
    let path = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let gem = |x, y| {
        p.add(Shape::convex_polygon(
            vec![at(x, y - 3.), at(x + 2., y), at(x, y + 3.), at(x - 2., y)],
            detail,
            Stroke::NONE,
        ));
    };
    match section {
        Section::Home => {
            path(&[(-9., 0.), (0., -8.), (9., 0.)]);
            path(&[(-6., -2.), (-6., 7.), (6., 7.), (6., -2.)]);
            gem(0., 1.);
        }
        Section::Quests => {
            path(&[
                (-6., -5.),
                (-6., -8.),
                (6., -8.),
                (6., 4.),
                (8., 4.),
                (8., 7.),
                (-7., 7.),
                (-7., 4.),
                (6., 4.),
            ]);
            path(&[(-6., -8.), (-3., -8.), (-3., 4.)]);
            path(&[(0., -4.), (3., -4.)]);
            p.line_segment([at(0., 0.), at(3., 0.)], Stroke::new(1.5_f32, detail));
        }
        Section::Items => {
            path(&[
                (-8., 6.),
                (-8., -4.),
                (-5., -7.),
                (5., -7.),
                (8., -4.),
                (8., 6.),
                (-8., 6.),
            ]);
            path(&[(-8., -1.), (8., -1.)]);
            gem(0., 0.);
        }
        Section::Character => {
            path(&[
                (-2., 8.),
                (-7., 4.),
                (-7., -4.),
                (0., -8.),
                (7., -4.),
                (7., 4.),
                (2., 8.),
            ]);
            path(&[(-7., -1.), (0., 1.), (7., -1.)]);
            path(&[(0., 1.), (0., 7.)]);
            gem(0., -4.);
        }
        Section::Combat => {
            for s in [-1., 1.] {
                path(&[
                    (-7. * s, 7.),
                    (6. * s, -6.),
                    (8. * s, -8.),
                    (7. * s, -4.),
                    (3. * s, 0.),
                ]);
                p.line_segment(
                    [at(-7. * s, 2.), at(-2. * s, 7.)],
                    Stroke::new(1.8_f32, detail),
                );
            }
        }
        Section::World => {
            p.circle_stroke(center, 8., stroke);
            path(&[(-4., 5.), (-1., -1.), (4., -5.), (1., 1.), (-4., 5.)]);
            p.circle_filled(center, 1.6, detail);
        }
        Section::Log => {
            p.circle_stroke(center, 6., stroke);
            for i in 0..8 {
                let v = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                p.line_segment(
                    [center + v * 6., center + v * 9.],
                    Stroke::new(2.4_f32, ink),
                );
            }
            gem(0., 0.);
        }
    }
}

#[test]
fn render_navigation_art_at_multiple_scales() {
    for scale in [1.0, 1.5, 2.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let pal = crate::theme::palette(false);
                wordmark(ui, pal);
                for sec in [
                    Section::Home,
                    Section::Quests,
                    Section::Items,
                    Section::Character,
                    Section::Combat,
                    Section::World,
                    Section::Log,
                ] {
                    let (rect, _) = ui.allocate_exact_size(vec2(24., 24.), egui::Sense::hover());
                    emblem(ui.painter(), rect.center(), sec, pal.quest, pal.item);
                }
            });
        });
        let meshes = ctx.tessellate(out.shapes, out.pixels_per_point);
        assert!(!meshes.is_empty());
        for m in meshes {
            if let egui::epaint::Primitive::Mesh(mesh) = m.primitive {
                assert!(mesh.is_valid());
                assert!(mesh.vertices.iter().all(|v| v.pos.is_finite()));
            }
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Section(Section),
    Back,
    Forward,
    Search,
    Copy,
    Watch,
    Moon,
    Sun,
    Help,
    Folder,
    Bell,
    Screen,
    Database,
    Commands,
    Compact,
    Link,
    Check,
    Alert,
    Flag,
    Pin,
    Bars,
    Hourglass,
    Hammer,
    Book,
    Route,
    Scales,
    Trophy,
    Scroll,
    Rebirth,
    Advancement,
    Gem,
    Castle,
    Spark,
    Armor,
    Target,
    Clock,
    Skull,
    Layers,
    Cloud,
    Key,
    Star,
    Timer,
}
pub(crate) const SETTINGS: [Icon; 6] = [
    Icon::Folder,
    Icon::Bell,
    Icon::Timer,
    Icon::Database,
    Icon::Screen,
    Icon::Commands,
];

impl Icon {
    pub(crate) fn tab(t: Tab) -> Self {
        use Icon::*;
        match t {
            Tab::Home | Tab::Inventory | Tab::Character | Tab::Fight | Tab::Log => {
                Section(section_of(t))
            }
            Tab::Trip => Flag,
            Tab::Map => Pin,
            Tab::Drops => Bars,
            Tab::Lockouts => Hourglass,
            Tab::Tradeskills => Hammer,
            Tab::History => Book,
            Tab::Quests => Check,
            Tab::Route => Route,
            Tab::Checklist => Target,
            Tab::Timers => Sun,
            Tab::Factions => Scales,
            Tab::Achievements => Trophy,
            Tab::Patches => Scroll,
            Tab::Spares => Copy,
            Tab::Exalts => Gem,
            Tab::Crawls => Castle,
            Tab::Reincarnation => Rebirth,
            Tab::LogSearch => Search,
            Tab::Potential => Spark,
            Tab::Gear => Armor,
            Tab::Fights => Scroll,
            Tab::Kills => Skull,
            Tab::Stacking => Layers,
            Tab::Sky => Cloud,
            Tab::Optimizer => Scales,
            Tab::Spawns => Timer,
            Tab::Session => Clock,
        }
    }

    pub(crate) fn draw(self, p: &egui::Painter, center: Pos2, ink: Color32, detail: Color32) {
        use Icon::*;
        let at = |x, y| center + vec2(x, y);
        let stroke = Stroke::new(1.55_f32, ink);
        let path = |points: &[(i8, i8)]| {
            p.add(Shape::line(
                points
                    .iter()
                    .map(|&(x, y)| at(x as f32, y as f32))
                    .collect(),
                stroke,
            ));
        };
        let ring = |x, y, r| {
            p.circle_stroke(at(x, y), r, stroke);
        };
        let mark = |x, y, u, v| {
            p.line_segment([at(x, y), at(u, v)], Stroke::new(1.8_f32, detail));
        };
        let dot = |x, y| {
            p.circle_filled(at(x, y), 1.5, detail);
        };
        match self {
            Section(sec) => emblem(p, center, sec, ink, detail),
            Back | Forward => {
                let d = if matches!(self, Back) { -1. } else { 1. };
                let s = Stroke::new(2.2_f32, ink);
                p.line_segment([at(-9. * d, 0.), at(9. * d, 0.)], s);
                p.add(Shape::line(
                    vec![at(2. * d, -6.), at(9. * d, 0.), at(2. * d, 6.)],
                    s,
                ));
            }
            Search => {
                ring(-2., -2., 5.5);
                mark(2., 2., 8., 8.);
            }
            Copy => {
                path(&[(-6, 3), (-8, 3), (-8, -8), (2, -8), (2, -6)]);
                path(&[(-4, -4), (6, -4), (6, 8), (-4, 8), (-4, -4)]);
                mark(-1., 0., 3., 0.);
                mark(-1., 4., 2., 4.);
            }
            Watch => {
                path(&[
                    (-9, 0),
                    (-5, -4),
                    (0, -5),
                    (5, -4),
                    (9, 0),
                    (5, 4),
                    (0, 5),
                    (-5, 4),
                    (-9, 0),
                ]);
                p.circle_filled(center, 2.6, detail);
            }
            Moon => {
                path(&[
                    (1, -8),
                    (-4, -7),
                    (-7, -4),
                    (-8, 0),
                    (-6, 5),
                    (-2, 7),
                    (3, 7),
                    (7, 3),
                    (2, 3),
                    (-2, 0),
                    (-2, -5),
                    (1, -8),
                ]);
                dot(5., -4.);
            }
            Sun => {
                ring(0., 0., 4.);
                for i in 0..8 {
                    let v = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                    p.line_segment(
                        [center + 6. * v, center + 9. * v],
                        Stroke::new(1.5_f32, detail),
                    );
                }
            }
            Help => {
                ring(0., 0., 8.);
                path(&[(-3, -3), (-2, -5), (2, -5), (3, -2), (0, 0), (0, 1)]);
                dot(0., 4.);
            }
            Folder => {
                path(&[
                    (-8, 6),
                    (-8, -7),
                    (-2, -7),
                    (0, -4),
                    (8, -4),
                    (8, 6),
                    (-8, 6),
                ]);
                mark(-5., -1., 5., -1.);
            }
            Bell => {
                path(&[
                    (-7, 4),
                    (-5, 0),
                    (-5, -4),
                    (-2, -7),
                    (2, -7),
                    (5, -4),
                    (5, 0),
                    (7, 4),
                    (-7, 4),
                ]);
                mark(-1., 7., 1., 7.);
            }
            Screen | Compact | Commands => {
                path(&[(-8, -6), (8, -6), (8, 5), (-8, 5), (-8, -6)]);
                match self {
                    Screen => mark(-4., 8., 4., 8.),
                    Compact => mark(-4., 2., 4., 2.),
                    _ => {
                        path(&[(-5, -3), (-2, 0), (-5, 2)]);
                        mark(0., 2., 4., 2.);
                    }
                }
            }
            Database => {
                for y in [-5., 0., 5.] {
                    p.add(Shape::ellipse_stroke(at(0., y), vec2(7., 2.5), stroke));
                }
                mark(-7., -5., -7., 5.);
                mark(7., -5., 7., 5.);
            }
            Link => {
                path(&[(-5, 0), (-8, 3), (-8, 6), (-6, 8), (-3, 8), (0, 5)]);
                path(&[(0, -5), (3, -8), (6, -8), (8, -6), (8, -3), (5, 0)]);
                mark(-4., 4., 4., -4.);
            }
            Check => {
                path(&[(7, 1), (7, 7), (-7, 7), (-7, -7), (3, -7)]);
                mark(-4., -1., -1., 2.);
                mark(-1., 2., 8., -7.);
            }
            Alert => {
                path(&[(0, -8), (9, 7), (-9, 7), (0, -8)]);
                mark(0., -2., 0., 1.);
                dot(0., 4.);
            }
            Flag => {
                path(&[
                    (-6, 8),
                    (-6, -8),
                    (0, -8),
                    (2, -6),
                    (8, -6),
                    (6, -2),
                    (8, 2),
                    (1, 2),
                    (-1, 0),
                    (-6, 0),
                ]);
                mark(-8., 8., -4., 8.);
            }
            Pin => {
                path(&[
                    (0, 8),
                    (-6, 0),
                    (-6, -5),
                    (-3, -8),
                    (3, -8),
                    (6, -5),
                    (6, 0),
                    (0, 8),
                ]);
                dot(0., -3.);
            }
            Bars => {
                path(&[(-8, -7), (-8, 7), (8, 7)]);
                for x in [-4., 1., 6.] {
                    mark(x, 4., x, -x - 1.);
                }
            }
            Hourglass => {
                path(&[
                    (-6, -8),
                    (6, -8),
                    (6, -5),
                    (-6, 5),
                    (-6, 8),
                    (6, 8),
                    (6, 5),
                    (-6, -5),
                    (-6, -8),
                ]);
                mark(-3., -5., 3., -5.);
            }
            Hammer => {
                path(&[(-6, -4), (-1, -9), (8, 0), (3, 5), (-6, -4)]);
                mark(-8., 8., -1., 1.);
                mark(-6., 9., 1., 2.);
            }
            Book => {
                path(&[
                    (0, -5),
                    (-4, -7),
                    (-8, -7),
                    (-8, 5),
                    (-4, 5),
                    (0, 7),
                    (4, 5),
                    (8, 5),
                    (8, -7),
                    (4, -7),
                    (0, -5),
                ]);
                mark(0., -5., 0., 7.);
            }
            Route => {
                ring(-6., 6., 2.);
                ring(6., -6., 2.);
                path(&[
                    (-4, 6),
                    (4, 6),
                    (7, 3),
                    (4, 0),
                    (-4, 0),
                    (-7, -3),
                    (-4, -6),
                    (4, -6),
                ]);
            }
            Scales => {
                path(&[(-6, -5), (6, -5)]);
                mark(0., -8., 0., 7.);
                mark(-4., 7., 4., 7.);
                for x in [-6, 6] {
                    path(&[(x, -5), (x - 3, 2), (x + 3, 2), (x, -5)]);
                }
            }
            Trophy => {
                path(&[(-5, -7), (5, -7), (4, 0), (0, 4), (-4, 0), (-5, -7)]);
                path(&[(-5, -5), (-9, -5), (-7, 0), (-4, 1)]);
                path(&[(5, -5), (9, -5), (7, 0), (4, 1)]);
                mark(0., 4., 0., 8.);
                mark(-4., 8., 4., 8.);
            }
            Scroll => emblem(p, center, crate::Section::Quests, ink, detail),
            Advancement => {
                path(&[(-7, 3), (0, -1), (7, 3)]);
                path(&[(-7, 8), (0, 4), (7, 8)]);
                p.add(Shape::convex_polygon(
                    vec![at(0., -10.), at(3., -6.), at(0., -3.), at(-3., -6.)],
                    detail,
                    Stroke::NONE,
                ));
            }
            Rebirth => {
                path(&[
                    (7, -2),
                    (4, -6),
                    (0, -7),
                    (-5, -5),
                    (-7, 0),
                    (-5, 5),
                    (0, 7),
                    (5, 5),
                ]);
                mark(7., -7., 7., -2.);
                mark(7., -2., 2., -2.);
            }
            Gem => {
                path(&[
                    (-8, -2),
                    (-4, -7),
                    (4, -7),
                    (8, -2),
                    (0, 8),
                    (-8, -2),
                    (8, -2),
                ]);
                mark(-3., -2., 0., 7.);
                mark(3., -2., 0., 7.);
            }
            Castle => {
                path(&[
                    (-7, 7),
                    (-7, -8),
                    (-4, -8),
                    (-4, -4),
                    (-1, -4),
                    (-1, -8),
                    (1, -8),
                    (1, -4),
                    (4, -4),
                    (4, -8),
                    (7, -8),
                    (7, 7),
                    (-7, 7),
                ]);
                path(&[(-2, 7), (-2, 2), (0, 0), (2, 2), (2, 7)]);
            }
            Spark => {
                path(&[
                    (-2, -8),
                    (0, -2),
                    (6, 0),
                    (0, 2),
                    (-2, 8),
                    (-4, 2),
                    (-9, 0),
                    (-4, -2),
                    (-2, -8),
                ]);
                mark(4., -6., 8., -6.);
                mark(6., -8., 6., -4.);
            }
            Armor => {
                path(&[
                    (-8, -6),
                    (-4, -8),
                    (0, -5),
                    (4, -8),
                    (8, -6),
                    (6, -1),
                    (5, 6),
                    (0, 8),
                    (-5, 6),
                    (-6, -1),
                    (-8, -6),
                ]);
                mark(0., -2., 0., 5.);
                mark(-4., 0., 4., 0.);
            }
            Target => {
                ring(0., 0., 7.);
                ring(0., 0., 3.);
                mark(0., 0., 8., -8.);
            }
            Clock | Timer => {
                let y = if matches!(self, Timer) {
                    mark(-2., -8., 2., -8.);
                    1.5
                } else {
                    0.
                };
                ring(0., y, 6.8);
                mark(0., y, 0., y - 4.);
                mark(0., y, 3., y + 2.);
            }
            Skull => {
                path(&[
                    (-4, 7),
                    (-4, 4),
                    (-7, 2),
                    (-7, -4),
                    (-4, -7),
                    (4, -7),
                    (7, -4),
                    (7, 2),
                    (4, 4),
                    (4, 7),
                    (-4, 7),
                ]);
                dot(-3., -1.);
                dot(3., -1.);
                mark(0., 5., 0., 7.);
            }
            Layers => {
                path(&[(-8, -4), (0, -8), (8, -4), (0, 0), (-8, -4)]);
                path(&[(-8, 0), (0, 4), (8, 0)]);
                mark(-8., 4., 0., 8.);
                mark(0., 8., 8., 4.);
            }
            Cloud => {
                path(&[
                    (-6, 5),
                    (-9, 2),
                    (-8, -2),
                    (-5, -3),
                    (-3, -7),
                    (2, -7),
                    (5, -2),
                    (8, -1),
                    (9, 3),
                    (6, 5),
                    (-6, 5),
                ]);
            }
            Key => {
                ring(-4., -4., 4.);
                path(&[(-1, -1), (7, 7), (9, 5)]);
                mark(4., 4., 6., 2.);
            }
            Star => {
                path(&[
                    (0, -9),
                    (3, -3),
                    (9, -2),
                    (4, 2),
                    (5, 8),
                    (0, 5),
                    (-5, 8),
                    (-4, 2),
                    (-9, -2),
                    (-3, -3),
                    (0, -9),
                ]);
            }
        }
    }
}
impl Icon {
    pub(crate) fn button(self, ui: &mut egui::Ui, label: &str) -> egui::Response {
        self.control(ui, label, ui.visuals().text_color(), false, vec2(0., 26.))
    }

    pub(crate) fn control(
        self,
        ui: &mut egui::Ui,
        label: &str,
        accent: Color32,
        selected: bool,
        min: egui::Vec2,
    ) -> egui::Response {
        let ink = if selected {
            nav::tab_ink(accent)
        } else {
            ui.visuals().text_color()
        };
        let mut job = egui::text::LayoutJob::default();
        let pad = ui.spacing().button_padding.x;
        job.append(
            label,
            24.,
            egui::TextFormat {
                font_id: egui::TextStyle::Button.resolve(ui.style()),
                color: ink,
                ..Default::default()
            },
        );
        let mut b = egui::Button::new(job)
            .min_size(min.max(vec2(20. + 2. * pad, 26.)))
            .rounding(6.);
        if selected {
            b = b.fill(accent).stroke(Stroke::new(1.0_f32, accent));
        }
        let r = ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand);
        let pos = if label.is_empty() {
            r.rect.center()
        } else {
            r.rect.left_center() + vec2(pad + 9., 0.)
        };
        let color = if selected { ink } else { accent };
        self.draw(ui.painter(), pos, color, color);
        r
    }
}

/// The drawn icon for an emoji at the start of a label ("📍 Jump to ..." -> Pin), and the rest of the text.
pub(crate) fn prefix_icon(text: &str) -> Option<(Icon, &str)> {
    use Icon::*;
    let (prefix, rest) = text.split_once(' ')?;
    let rest = rest.trim_start();
    let glyph = match prefix {
        "🏰" => Castle,
        "⏱" => Clock,
        "💰" | "🗄" | "💾" => Database,
        "✨" | "💡" => Spark,
        "💎" | "🎁" => Gem,
        "⭐" | "★" => Star,
        "🌟" if rest.starts_with("AA") => Advancement,
        "🌟" => Star,
        "💀" | "🎯" => Target,
        "☠" => Skull,
        "🎟" | "♻" | "⬆" | "🔄" => Rebirth,
        "📜" => Scroll,
        "📍" | "📌" => Pin,
        "🗺" => Route,
        "🔗" | "🔌" => Link,
        "🔊" | "🔔" => Bell,
        "🚩" => Flag,
        "✔" | "✅" => Check,
        "⚠" => Alert,
        "🎒" => Section(crate::Section::Items),
        "🏆" => Trophy,
        "🔑" | "🗝" => Key,
        "🗡" | "⚔" => Section(crate::Section::Combat),
        "👤" => Section(crate::Section::Character),
        "🏠" => Section(crate::Section::Home),
        "📰" | "📖" | "📚" => Book,
        "📊" | "📈" => Bars,
        "🔍" | "🔎" => Search,
        "📋" => Copy,
        "👁" => Watch,
        "🛡" => Armor,
        "⏳" => Hourglass,
        "⏰" => Timer,
        "🔨" | "⚒" => Hammer,
        "⚖" => Scales,
        "☁" => Cloud,
        "❓" => Help,
        "📂" | "📁" => Folder,
        "🖥" => Screen,
        _ => return None,
    };
    Some((glyph, rest))
}

pub(crate) fn heading(ui: &mut egui::Ui, title: &str, accent: Color32, ink: Color32, size: f32) {
    use Icon::*;
    let (glyph, rest) = match prefix_icon(title) {
        Some(x) => x,
        None => (
            match title {
                "Setup checklist" => Check,
                "Game folders" => Folder,
                "Look, feel and help" | "Display" => Screen,
                "Loot alerts" | "Overlay & problem alerts" => Bell,
                "Quest data" => Database,
                "Game commands" => Commands,
                "Log reader activity" => Bars,
                _ => {
                    ui.label(RichText::new(title).strong().size(size).color(ink));
                    return;
                }
            },
            title,
        ),
    };
    // Reserve a separate column on every line. A Label can reset first-line
    // indentation when egui lays it out in a wrapping horizontal row.
    const ICON: f32 = 20.;
    const GAP: f32 = 6.;
    let width = (ui.available_width() - ICON - GAP).max(1.);
    let text = ui.painter().layout(
        rest.to_owned(),
        egui::FontId::proportional(size),
        ink,
        width,
    );
    let height = text.size().y.max(ICON);
    let (rect, response) = ui.allocate_exact_size(
        vec2(ICON + GAP + text.size().x, height),
        egui::Sense::hover(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, rest));
    if matches!(glyph, Advancement) {
        response.on_hover_text("Alternate Advancement points");
    }
    let center = rect.left_center() + vec2(ICON / 2., 0.);
    glyph.draw(ui.painter(), center, accent, accent);
    let origin = rect.left_top() + vec2(ICON + GAP, (height - text.size().y) / 2.);
    ui.painter().galley(origin, text, ink);
}


impl Icon {
    /// Draw at any size (the icons are designed 18 points across).
    pub(crate) fn draw_sized(self, p: &egui::Painter, center: Pos2, size: f32, ink: Color32, detail: Color32) {
        let s = size / 18.0;
        if (s - 1.0).abs() < 0.02 {
            self.draw(p, center, ink, detail);
            return;
        }
        let layer = p.layer_id();
        let start = p.ctx().graphics_mut(|g| g.entry(layer).next_idx().0);
        self.draw(p, center, ink, detail);
        let end = p.ctx().graphics_mut(|g| g.entry(layer).next_idx().0);
        // scale about the centre
        let t = egui::emath::TSTransform::new(center.to_vec2() * (1.0 - s), s);
        p.ctx().graphics_mut(|g| {
            let list = g.entry(layer);
            for i in start..end {
                list.mutate_shape(egui::layers::ShapeIdx(i), |c| c.shape.transform(t));
            }
        });
    }
}

/// A label's text with its leading emoji taken off and room left for a drawn icon.
struct Iconic {
    job: egui::text::LayoutJob,
    icon: Icon,
    color: Color32,
    size: f32,
    row: f32,
}

fn iconic(ui: &egui::Ui, rt: &RichText) -> Option<Iconic> {
    let text = rt.text();
    let (icon, rest) = prefix_icon(text)?;
    let cut = text.len() - rest.len();
    let mut job = egui::text::LayoutJob::default();
    rt.clone().append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::Center);
    if job.text.len() < cut || job.sections.is_empty() {
        return None;
    }
    job.text = job.text[cut..].to_string();
    for sec in &mut job.sections {
        sec.byte_range = sec.byte_range.start.saturating_sub(cut)..sec.byte_range.end.saturating_sub(cut);
    }
    job.sections.retain(|s| !s.byte_range.is_empty());
    let first = job.sections.first()?;
    let size = first.format.font_id.size;
    let row = ui.fonts(|f| f.row_height(&first.format.font_id));
    let color = if first.format.color == Color32::PLACEHOLDER { ui.visuals().text_color() } else { first.format.color };
    let icon_px = (size * 1.2).round();
    job.sections[0].leading_space = icon_px + 3.0;
    Some(Iconic { job, icon, color, size: icon_px, row })
}

impl Iconic {
    fn paint(&self, ui: &egui::Ui, left: f32, top: f32, ink: Option<Color32>) {
        let c = ink.unwrap_or(self.color);
        let center = egui::pos2(left + self.size / 2.0, top + self.row / 2.0);
        self.icon.draw_sized(ui.painter(), center, self.size, c, c);
    }
}

/// ui.label, with a leading emoji drawn as one of the app's icons.
pub(crate) fn label(ui: &mut egui::Ui, text: impl Into<RichText>) -> egui::Response {
    let rt: RichText = text.into();
    match iconic(ui, &rt) {
        Some(mut ic) if ui.layout().is_horizontal() => {
            // in a row egui sets the first line's indent itself, so the icon gets its own space -
            // kept together as one widget, so a table (Grid) still sees one cell
            ic.job.sections[0].leading_space = 0.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let (rect, _) = ui.allocate_exact_size(vec2(ic.size, ic.row), egui::Sense::hover());
                let r = ui.label(ic.job.clone());
                ic.paint(ui, rect.left(), r.rect.top(), None);
                r
            })
            .inner
        }
        Some(ic) => {
            let r = ui.label(ic.job.clone());
            ic.paint(ui, r.rect.left(), r.rect.top(), None);
            r
        }
        None => ui.label(rt),
    }
}

fn button_with(ui: &mut egui::Ui, rt: RichText, small: bool) -> egui::Response {
    match iconic(ui, &rt) {
        Some(ic) => {
            let mut b = egui::Button::new(ic.job.clone());
            if small {
                b = b.small();
            }
            let r = ui.add(b);
            let pad = if small { 0.0 } else { ui.spacing().button_padding.x };
            let ink = if r.hovered() || r.has_focus() { Some(ui.visuals().widgets.hovered.fg_stroke.color) } else { None };
            let ink = if ic.color == ui.visuals().text_color() { ink.or(Some(ic.color)) } else { Some(ic.color) };
            ic.paint(ui, r.rect.left() + pad, r.rect.center().y - ic.row / 2.0, ink);
            r
        }
        None => {
            if small {
                ui.small_button(rt)
            } else {
                ui.button(rt)
            }
        }
    }
}

/// ui.button, with a leading emoji drawn as one of the app's icons.
pub(crate) fn button(ui: &mut egui::Ui, text: impl Into<RichText>) -> egui::Response {
    button_with(ui, text.into(), false)
}

/// ui.small_button, with a leading emoji drawn as one of the app's icons.
pub(crate) fn small_button(ui: &mut egui::Ui, text: impl Into<RichText>) -> egui::Response {
    button_with(ui, text.into(), true)
}

/// ui.checkbox, with a leading emoji drawn as one of the app's icons.
pub(crate) fn checkbox(ui: &mut egui::Ui, on: &mut bool, text: impl Into<RichText>) -> egui::Response {
    let rt: RichText = text.into();
    match iconic(ui, &rt) {
        Some(ic) => {
            let r = ui.checkbox(on, ic.job.clone());
            let x = r.rect.left() + ui.spacing().icon_width + ui.spacing().icon_spacing;
            ic.paint(ui, x, r.rect.center().y - ic.row / 2.0, None);
            r
        }
        None => ui.checkbox(on, rt),
    }
}

#[test]
fn dashboard_icon_clearance() {
    for scale in [1., 1.5, 2.] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        for (title, size, width) in [
            ("★ Tracked quests (3)", 16., 280.),
            ("⚠ Needs your attention (3)", 16., 136.),
            ("⏱ This Session", 20., 240.),
            ("⭐ Experience from kills", 12., 150.),
            ("🌟 AA Points", 12., 150.),
            ("🏰 Recent Dungeon Crawls", 15., 180.),
        ] {
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(width);
                    ui.horizontal_wrapped(|ui| {
                        heading(ui, title, Color32::GOLD, Color32::WHITE, size);
                    });
                });
            });
            let mut icon = egui::Rect::NOTHING;
            let mut label = egui::Rect::NOTHING;
            for clipped in out.shapes {
                let b = clipped.shape.visual_bounding_rect();
                match clipped.shape {
                    Shape::Text(_) => label = label.union(b),
                    Shape::LineSegment { .. } | Shape::Path(_) | Shape::Circle(_) => {
                        icon = icon.union(b)
                    }
                    _ => {}
                }
            }
            assert!(icon.is_positive() && label.is_positive());
            assert!(
                label.left() - icon.right() >= 4.,
                "{title} at {scale}: {icon:?} {label:?}"
            );
        }
    }
}
#[test]
fn themed_controls_fit_and_render() {
    for scale in [1.0, 1.5, 2.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let pal = crate::theme::palette(false);
                ui.set_width(500.);
                ui.horizontal_wrapped(|ui| {
                    let mut last = None;
                    for (i, icon) in [
                        Icon::Back,
                        Icon::Forward,
                        Icon::Help,
                        Icon::Search,
                        Icon::Watch,
                        Icon::Moon,
                        Icon::Compact,
                    ]
                    .into_iter()
                    .chain(SETTINGS)
                    .chain(
                        [
                            Tab::Home,
                            Tab::Trip,
                            Tab::Map,
                            Tab::Drops,
                            Tab::Lockouts,
                            Tab::Character,
                            Tab::Tradeskills,
                            Tab::Inventory,
                            Tab::History,
                            Tab::Quests,
                            Tab::Route,
                            Tab::Checklist,
                            Tab::Timers,
                            Tab::Factions,
                            Tab::Achievements,
                            Tab::Patches,
                            Tab::Spares,
                            Tab::Exalts,
                            Tab::Crawls,
                            Tab::Reincarnation,
                            Tab::LogSearch,
                            Tab::Potential,
                            Tab::Gear,
                            Tab::Fight,
                            Tab::Fights,
                            Tab::Kills,
                            Tab::Stacking,
                            Tab::Sky,
                            Tab::Optimizer,
                            Tab::Spawns,
                            Tab::Session,
                            Tab::Log,
                        ]
                        .into_iter()
                        .map(Icon::tab),
                    )
                    .enumerate()
                    {
                        let label = if i < 2 { "" } else { "Quest Items" };
                        let r = icon.control(ui, label, pal.item, i % 2 == 0, vec2(0., 29.));
                        assert!(r.rect.height() >= 26.);
                        if !label.is_empty() {
                            let text = ui.painter().layout_no_wrap(
                                label.to_string(),
                                egui::TextStyle::Button.resolve(ui.style()),
                                pal.item,
                            );
                            assert!(r.rect.width() >= text.size().x + 22.);
                        }
                        if let Some(prev) = last {
                            assert!(!r.rect.intersects(prev));
                        }
                        last = Some(r.rect);
                    }
                });
            });
        });
        assert!(!ctx.tessellate(out.shapes, out.pixels_per_point).is_empty());
    }
}
