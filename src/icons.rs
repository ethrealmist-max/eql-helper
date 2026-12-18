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

/// What an icon means, for its hover text. Looks at the start of the label ("🏦 get", "📦 GET"...).
pub fn tip(label: &str) -> Option<&'static str> {
    let t = label.trim_start();
    let word = t.split_whitespace().nth(1).unwrap_or("").to_uppercase();
    // badges where the word after the icon decides
    match word.as_str() {
        "KILL" => return Some("Kill: hunt this mob (or what drops the item) and loot it"),
        "TALK" => return Some("Talk: hail the NPC and say the words in the step"),
        "HAND" => return Some("Hand in: give the item(s) to the NPC to finish this step"),
        "FORAGE" => return Some("Forage: use the Forage skill in this zone to find it"),
        "GROUND" | "PICK" => return Some("Ground spawn: pick it up off the ground - it appears at set spots"),
        "BUY" => return Some("Buy: a vendor sells it"),
        "CRAFT" => return Some("Craft: make it with a tradeskill combine"),
        "QUEST" => return Some("Quest reward: you get it from another quest"),
        "TOWN" => return Some("Town errand: bank, vendor or a hand-in in a city"),
        "TRAVEL" => return Some("Travel: this stop is off the continent you're on"),
        _ => {}
    }
    let first: String = t.chars().take_while(|c| !c.is_whitespace()).collect();
    Some(match first.trim_end_matches('\u{fe0f}') {
        "🏦" => "Take out of storage: this item is in your bank, Dragon's Hoard or Tradeskill Depot - get it before the hand-in",
        "📦" => {
            if word == "GET" {
                "Get: collect this item (loot, buy or make it)"
            } else {
                "Your inventory export (/outputfile inventory) - what the app knows you're holding"
            }
        }
        "✋" => "Get: collect this item (loot, buy or make it)",
        "🎒" => "In your bags (carried)",
        "🏰" => "In your bank",
        "🐉" => "In your Dragon's Hoard",
        "⚒" => "In your Tradeskill Depot / a tradeskill combine",
        "💰" => "Coin / sold to a vendor",
        "🗝" => "On your key ring",
        "💬" => "Talk: hail the NPC and say the words in the step",
        "🎁" => "Hand in: give the item(s) to the NPC",
        "⚔" => "Kill: hunt this mob and loot it",
        "🌿" => "Forage it",
        "✨" => "Ground spawn: pick it up off the ground",
        "📜" => "Quest",
        "👑" => "Epic quest",
        "🛡" => "Armor quest",
        "💎" => "Ring / Exaltation",
        "🌟" => "First time you've looted this",
        "★" => "Named mob / a step you're tracking",
        "⚠" => "Problem: something needs fixing (loot filter, storage, missing data)",
        "📍" => "A location - click to copy the /way command",
        "🔔" => "Recent alerts",
        "💀" => "You died / Shadow Knight",
        "✔" => "Done",
        _ => return None,
    })
}

/// Add the icon's meaning as hover text (when it has one).
pub trait IconTip {
    fn icon_tip(self, label: &str) -> Self;
}

impl IconTip for eframe::egui::Response {
    fn icon_tip(self, label: &str) -> Self {
        match tip(label) {
            Some(t) => self.on_hover_text(t),
            None => self,
        }
    }
}

#[cfg(test)]
mod tip_tests {
    #[test]
    fn tips() {
        assert!(super::tip("🏦 get").unwrap().starts_with("Take out"));
        assert!(super::tip("📦 GET").unwrap().starts_with("Get"));
        assert!(super::tip("⚔ KILL").unwrap().starts_with("Kill"));
        assert!(super::tip("💬 TALK").unwrap().starts_with("Talk"));
        assert!(super::tip("hello").is_none());
    }
}
