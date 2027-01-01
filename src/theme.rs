//! Colors: a multi-colored "Color mode" and a dim, low-contrast "Night mode".

use eframe::egui::{self, Color32, Rounding, Stroke};

#[derive(Clone, Copy)]
pub struct Palette {
    pub item: Color32,
    pub quest: Color32,
    pub reward: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub amber: Color32,
    pub accent: Color32,
    pub weak: Color32,
    pub teal: Color32,
    pub pink: Color32,
    pub violet: Color32,
    pub orange: Color32,
    pub fresh_bg: Color32,
    pub header_bg: Color32,
    /// Inventory, History, Checklist, Timers
    pub tabs: [Color32; 4],
    /// Kunark, Antonica, Faydwer, Odus, Luclin, Planes, Supplies
    pub conts: [Color32; 7],
}

fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub fn palette(night: bool) -> Palette {
    let p = Palette {
        item: hex(0xeec58f),   // gold
        quest: hex(0xc2c9f3),  // pale periwinkle
        reward: hex(0x7ee08a), // green
        good: hex(0x5fe0a8),   // mint
        warn: hex(0xff6b6b),   // coral red
        amber: hex(0xffb347),  // amber
        accent: hex(0xff96a7), // rose (Zirael)
        weak: hex(0xc3bccb),   // grey-mauve
        teal: hex(0x3fd0c9),
        pink: hex(0xf69aa9),
        violet: hex(0xd2b7ef),
        orange: hex(0xff9f5a),
        fresh_bg: Color32::from_rgba_premultiplied(14, 11, 4, 14),
        header_bg: hex(0x1d1923),
        tabs: [hex(0xeec58f), hex(0xff96a7), hex(0xd2b7ef), hex(0xc2c9f3)],
        conts: [hex(0x7ee08a), hex(0xffb347), hex(0xc2c9f3), hex(0xff96a7), hex(0xd2b7ef), hex(0xf69aa9), hex(0xc9cfdc)],
    };
    if !night {
        return p;
    }
    // night: same hues, much dimmer and greyer
    let d = |c: Color32| {
        let [r, g, b, _] = c.to_array();
        let grey = r as f32 * 0.3 + g as f32 * 0.59 + b as f32 * 0.11;
        let mix = |x: u8| ((x as f32 * 0.55 + grey * 0.45) * 0.74) as u8;
        Color32::from_rgb(mix(r), mix(g), mix(b))
    };
    Palette {
        item: d(p.item),
        quest: d(p.quest),
        reward: d(p.reward),
        good: d(p.good),
        warn: d(p.warn),
        amber: d(p.amber),
        accent: d(p.accent),
        weak: hex(0x999eac),
        teal: d(p.teal),
        pink: d(p.pink),
        violet: d(p.violet),
        orange: d(p.orange),
        fresh_bg: Color32::from_rgba_premultiplied(8, 7, 3, 10),
        header_bg: hex(0x111219),
        tabs: p.tabs.map(d),
        conts: p.conts.map(d),
    }
}

pub fn apply(ctx: &egui::Context, night: bool) {
    let mut v = egui::Visuals::dark();
    let r = Rounding::same(6.0);
    let set = |w: &mut egui::style::WidgetVisuals, bg: Color32, stroke: Color32, fg: Color32| {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.bg_stroke = Stroke::new(1.0_f32, stroke);
        w.fg_stroke = Stroke::new(1.0_f32, fg);
        w.rounding = r;
    };
    if night {
        // very dark, dim text - easy on tired eyes
        v.panel_fill = hex(0x0c0d11);
        v.window_fill = hex(0x101116);
        v.extreme_bg_color = hex(0x08090c);
        v.faint_bg_color = hex(0x121319);
        v.code_bg_color = hex(0x121319);
        v.override_text_color = Some(hex(0x9c9fab));
        v.hyperlink_color = hex(0x6f8fa8);
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(70, 90, 110, 120);
        v.selection.stroke = Stroke::new(1.0_f32, hex(0xb8c2cc));
        v.window_stroke = Stroke::new(1.0_f32, hex(0x1f2129));
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, hex(0x1e2028));
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, hex(0x9c9fab));
        set(&mut v.widgets.inactive, hex(0x191b22), hex(0x262932), hex(0xa7aab6));
        set(&mut v.widgets.hovered, hex(0x23262f), hex(0x4b5566), hex(0xc8cbd4));
        set(&mut v.widgets.active, hex(0x2c313c), hex(0x5f6f80), hex(0xdcdfe6));
        set(&mut v.widgets.open, hex(0x20232b), hex(0x3c4350), hex(0xc0c3cc));
    } else {
        // dark slate-blue base so the colors pop
        v.panel_fill = hex(0x100f16);
        v.window_fill = hex(0x201b26);
        v.extreme_bg_color = hex(0x0d0b11);
        v.faint_bg_color = hex(0x211c28);
        v.code_bg_color = hex(0x2c2331);
        v.override_text_color = Some(hex(0xe8ecf4));
        v.hyperlink_color = hex(0xc2c9f3);
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(168, 52, 83, 145);
        v.selection.stroke = Stroke::new(1.0_f32, hex(0xd8fff9));
        v.window_stroke = Stroke::new(1.0_f32, hex(0x473443));
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, hex(0x443947));
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, hex(0xe8ecf4));
        set(&mut v.widgets.inactive, hex(0x2b2431), hex(0x574959), hex(0xeef1f7));
        set(&mut v.widgets.hovered, hex(0x452637), hex(0xff96a7), hex(0xffffff));
        set(&mut v.widgets.active, hex(0x703345), hex(0xffbdc5), hex(0xffffff));
        set(&mut v.widgets.open, hex(0x492733), hex(0xff96a7), hex(0xffffff));
    }
    ctx.set_visuals(v);
}

/// 0 = colour, 1 = night (dim), 2 = high contrast (black background, brighter colours, white text)
pub fn palette_mode(mode: u8) -> Palette {
    if mode != 2 {
        return palette(mode == 1);
    }
    let p = palette(false);
    let b = |c: Color32| {
        let [r, g, bl, _] = c.to_array();
        let up = |x: u8| (x as f32 + (255.0 - x as f32) * 0.3) as u8;
        Color32::from_rgb(up(r), up(g), up(bl))
    };
    Palette {
        item: b(p.item),
        quest: b(p.quest),
        reward: b(p.reward),
        good: b(p.good),
        warn: hex(0xff8080),
        amber: b(p.amber),
        accent: b(p.accent),
        weak: hex(0xc8cedc),
        teal: b(p.teal),
        pink: b(p.pink),
        violet: b(p.violet),
        orange: b(p.orange),
        fresh_bg: Color32::from_rgba_premultiplied(20, 16, 4, 20),
        header_bg: hex(0x000000),
        tabs: p.tabs.map(b),
        conts: p.conts.map(b),
    }
}

pub fn apply_mode(ctx: &egui::Context, mode: u8) {
    apply(ctx, mode == 1);
    if mode != 2 {
        return;
    }
    let mut v = ctx.style().visuals.clone();
    v.panel_fill = hex(0x000000);
    v.window_fill = hex(0x0b0b0e);
    v.extreme_bg_color = hex(0x000000);
    v.faint_bg_color = hex(0x101014);
    v.override_text_color = Some(hex(0xffffff));
    v.window_stroke = Stroke::new(1.5_f32, hex(0xa0b0d0));
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, hex(0x707890));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, hex(0xffffff));
    v.widgets.inactive.bg_fill = hex(0x1a1a22);
    v.widgets.inactive.weak_bg_fill = hex(0x1a1a22);
    v.widgets.inactive.bg_stroke = Stroke::new(1.5_f32, hex(0x9aa6c4));
    v.widgets.inactive.fg_stroke = Stroke::new(1.5_f32, hex(0xffffff));
    v.widgets.hovered.bg_stroke = Stroke::new(2.0_f32, hex(0xffe060));
    ctx.set_visuals(v);
}
