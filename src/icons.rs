//! Little fantasy icons. All of these are in egui's bundled emoji font (monochrome),
//! so they take the color of the text they sit in - a class icon in the class color.

pub fn class(c: &str) -> &'static str {
    match c {
        "Warrior" => "⚔",
        "Shadow Knight" => "💀",
        "Monk" => "👊",
        "Necromancer" => "☠",
        "Shaman" => "🗿",
        "Beastlord" => "🐾",
        "Berserker" => "💢",
        "Bard" => "🎵",
        "Cleric" => "✝",
        "Druid" => "🌿",
        "Enchanter" => "🔮",
        "Magician" => "🔥",
        "Paladin" => "🛡",
        "Ranger" => "🎯",
        "Rogue" => "🗡",
        "Wizard" => "⚡",
        "All Iksar" => "🐉",
        "Di'Zok Rings" => "💎",
        _ => "📜",
    }
}

/// Quest kind marker
pub fn quest_kind(k: &str) -> &'static str {
    match k {
        "epic" => "👑",
        "armor" => "🛡",
        "ring" => "💎",
        "access" => "🏰",
        _ => "📜",
    }
}

/// Step badge: icon + word
pub fn step(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "talk" => ("💬", "TALK"),
        "turnin" => ("🎁", "HAND IN"),
        _ => ("✋", "GET"),
    }
}

/// How to get an item
pub fn how(h: &str) -> (&'static str, &'static str) {
    match h {
        "kill" => ("⚔", "KILL"),
        "forage" => ("🌿", "FORAGE"),
        "ground" => ("✨", "GROUND SPAWN"),
        "buy" => ("💰", "BUY"),
        "craft" => ("⚒", "CRAFT"),
        "quest" => ("📜", "QUEST"),
        _ => ("✋", "GET"),
    }
}

/// Where looted things went
pub fn place(loc: Option<&str>) -> (&'static str, String) {
    match loc {
        None => ("🎒", "Bags".into()),
        Some(l) => {
            let low = l.to_lowercase();
            let icon = if low.contains("hoard") {
                "🐉"
            } else if low.contains("depot") || low.contains("tradeskill") {
                "⚒"
            } else if low.contains("currency") || low.contains("sold") {
                "💰"
            } else if low.contains("bank") {
                "🏰"
            } else if low.contains("key") {
                "🗝"
            } else {
                "📦"
            };
            (icon, l.to_string())
        }
    }
}
