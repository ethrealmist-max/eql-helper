//! Everything that arrives from the background threads and the log tailer, handled once a frame.

use super::*;

impl App {
    pub(crate) fn drain(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Ev::Status(s) => self.status = s,
                Ev::Progress(d, t, n) => {
                    self.progress = Some((d, t));
                    self.status = format!("{n}... ({d}/{t})");
                }
                Ev::ScanDone(rows, cancelled, counts) => {
                    self.inv_have.clear();
                    self.loot_since_scan.clear();
                    self.inv_where.clear();
                    self.loot_where.clear();
                    if !cancelled {
                        self.save_inventory_snapshot(&counts);
                    }
                    self.load_counts(&counts);
                    self.refresh_checklist(true);
                    self.busy = false;
                    self.storage_reminder();
                    self.cancel = None;
                    self.progress = None;
                    let chars: HashSet<_> = rows.iter().map(|r| r.character.clone()).collect();
                    let items: HashSet<_> = rows.iter().map(|r| (r.character.clone(), r.item.clone())).collect();
                    self.status = if cancelled {
                        format!("Scan cancelled - showing the {} quest items found so far.", items.len())
                    } else {
                        format!(
                            "Done: {} quest items across {} character(s). Double-click a row to open its quest page.",
                            items.len(),
                            chars.len()
                        )
                    };
                    // keep manual lookups / loot rows, replace scan rows
                    self.rows.retain(|r| r.location == "lookup" || r.location.starts_with("just looted") || r.location.starts_with("looted -> ") || r.location.starts_with("SOLD to "));
                    self.rows.extend(rows);
                    self.selected = None;
                    self.apply_sort();
                }
                Ev::Lookup(name, res) => {
                    if res.not_found {
                        self.status = format!("{name}: not found on EQL Wiki or Allakhazam. {}", res.notes);
                    } else if !res.is_questy() {
                        self.status = format!("{}: not a quest item ({}).", res.item, res.source);
                    } else {
                        let inv = InvRow { character: "-".into(), item: name, location: "lookup".into(), count: String::new() };
                        self.add_fresh(rows_for(&inv, &res));
                        self.status = format!("{}: {} quest(s) found ({}).", res.item, res.quests.len(), res.source);
                    }
                }
                Ev::Loot(raw, res, who, from_history, stored, qty) => {
                    let place = { let (i, l) = icons::place(stored.as_deref()); format!(" -> {i} {l}") };
                    if res.not_found && !res.notes.is_empty() && !from_history {
                        // lookup failed (e.g. offline) - don't store a bad answer
                        self.feed_dim(&format!("{raw} - couldn't look it up right now"));
                        continue;
                    }
                    let entry = {
                        let mut h = self.history.lock().unwrap_or_else(|e| e.into_inner());
                        let e = h.record(&raw, &who, &res, !from_history);
                        h.save();
                        e
                    };
                    self.rebuild_history_rows();
                    *self.loot_since_scan.entry(checklist::norm(&res.item)).or_insert(0) += qty.max(1);
                    if !who.is_empty() {
                        self.log_char = Some(who.clone());
                    }
                    let went = stored.as_deref().map(Place::from_location).unwrap_or(Place::Carried);
                    self.loot_where.entry(checklist::norm(&res.item)).or_default().push((who.clone(), went, qty.max(1)));
                    self.refresh_checklist(true);
                    // just looted a quest item your loot filter will sell or skip, and you still need it
                    if !from_history && !self.lf.by_item.is_empty() {
                        if let Some(w) = self.lf_warn(&res.item).filter(|w| w.starts_with('⚠')) {
                            if self.lf_warned.insert(checklist::norm(&res.item)) {
                                let quests = self.needed_by(&res.item);
                                let mut lines = vec![w.trim_start_matches("⚠ ").to_string()];
                                lines.extend(quests.iter().take(2).map(|q| format!("needed for {q}")));
                                lines.push("Change it in the loot window's Edit Filters before it's sold".into());
                                self.problem(format!("Your loot filter will sell or skip {}", res.item), lines);
                            }
                        }
                    }
                    if self.is_ignored(&raw) {
                        if entry.is_quest() || self.settings.log_all_loot {
                            self.feed_loot(&format!("{raw}{place} looted (alerts off, looted {}x)", entry.times));
                        }
                    } else if entry.is_quest() {
                        let first = entry.times == 1;
                        if first || self.settings.alert_repeats {
                            self.feed.push((clock(), FeedLine::Hit(res.clone(), entry.times, stored.clone())));
                            if first {
                                let character = if who.is_empty() { "looted".to_string() } else { who.clone() };
                                let location = match &stored {
                                    Some(l) => format!("looted -> {l}"),
                                    None => "looted -> Bags".into(),
                                };
                                let inv = InvRow { character, item: raw.clone(), location, count: qty.to_string() };
                                self.add_fresh(rows_for(&inv, &res));
                            }
                            let to_storage = stored.as_deref().map(|l| Place::from_location(l) != Place::Carried).unwrap_or(false);
                            self.alert_with(&res, !(to_storage && self.settings.silent_storage));
                            self.toast_loot(&res, stored.as_deref(), entry.times);
                        } else {
                            let q = res
                                .quests
                                .first()
                                .map(|q| format!(" - {}: {}{}", q.role.label(), q.title, if res.quests.len() > 1 { format!(" +{} more", res.quests.len() - 1) } else { String::new() }))
                                .unwrap_or_default();
                            self.feed_loot(&format!("{raw}{place} again (looted {}x){q}", entry.times));
                        }
                    } else if self.settings.log_all_loot {
                        self.feed_loot(&format!("{raw}{place} - not a quest item"));
                    }
                }
                Ev::Info(s) => self.feed_dim(&s),
                Ev::OutputFile(name) => {
                    self.out_file = Some(name);
                }
                Ev::WikiChanges(res) => {
                    self.wiki_result = Some(res);
                }
                Ev::AchHow(res) => match res {
                    Ok(n) => {
                        self.feed_dim(&format!("Achievement guides updated from the EQL wiki ({n} achievements)"));
                        self.toast(ToastKind::Info, "🏆", "Achievement guides updated".into(), vec![format!("{n} achievements from the EQL wiki")]);
                    }
                    Err(e) => self.feed_dim(&format!("Couldn't update achievement guides: {e}")),
                },
                Ev::Eqp(res) => self.on_eqp(res),
                Ev::WikiFound(q, res) => self.on_wiki_found(q, res),
                Ev::WikiSign(res) => self.on_wiki_sign(res),
                Ev::Patch(res) => self.on_patch_notes(res),
                Ev::QuestData(res) => {
                    self.qd_busy = false;
                    match res {
                        Ok(mut log) => {
                            self.qdata = quests::load();
                            self.cl_progress.rekey(&self.qdata);
                    self.entries = checklist::entries();
                    checklist::add_known_ways(&mut self.entries, &self.qdata);
                    self.name_ix = std::cell::OnceCell::new();
                            self.refresh_checklist(false);
                            self.status = format!("Quest data updated from eqlwiki - {} quests.", self.qdata.quests.len());
                            let changed = std::mem::take(&mut self.wiki_changed);
                            self.settings.wiki_checked = if self.wiki_started > 0 { self.wiki_started } else { history::now_secs() };
                            self.wiki_started = 0;
                            self.settings.wiki_asked = history::now_secs();
                            self.save_settings();
                            let summary = questdiff::load().first().map(|u| u.lines.first().cloned().unwrap_or_default()).unwrap_or_default();
                            if changed.is_empty() {
                                self.toast(ToastKind::Info, "📥", "Quest data updated".into(), vec![summary]);
                            } else {
                                let mut l = vec![format!("{} wiki page(s) changed:", changed.len())];
                                l.push(changed.iter().take(5).cloned().collect::<Vec<_>>().join(", ") + if changed.len() > 5 { ", ..." } else { "" });
                                self.toast(ToastKind::Info, "📥", "Quest data updated from the wiki".into(), l);
                                log.insert(0, format!("Automatic update - changed on the wiki: {}", changed.join(", ")));
                            }
                            self.qd_log = log;
                        }
                        Err(e) => {
                            self.status = format!("Quest data update failed: {e}");
                            if !self.wiki_changed.is_empty() {
                                self.settings.wiki_asked = wiki_watch::retry_soon(history::now_secs());
                                self.save_settings();
                            }
                            errlog::note(&format!("quest data update failed: {e}"));
                            self.qd_log = vec![format!("Failed: {e}"), "Your current quest data was kept.".into()];
                        }
                    }
                }
                Ev::Loc(y, x, z) => {
                    if let Some(zn) = self.current_zone.clone() {
                        self.my_loc = Some((zn, y, x, z));
                    }
                }
                Ev::UpdateChecked(r) => match r {
                    Ok(rel) => {
                        let newer = rel.version > selfupdate::this_version() && rel.tag != self.settings.update_skip;
                        let first = self.upd_release.as_ref().map(|o| o.tag != rel.tag).unwrap_or(true);
                        let tag = rel.tag.clone();
                        self.upd_release = Some(rel);
                        self.upd_stage = selfupdate::Stage::Idle;
                        if newer && first {
                            self.toast(ToastKind::Info, "⬆", format!("EQL Helper {tag} is out"), vec!["Settings > Data & updates to see what's new and update".into()]);
                        }
                    }
                    Err(e) => {
                        self.upd_stage = if e.contains("no releases") { selfupdate::Stage::Idle } else { selfupdate::Stage::Failed(format!("Couldn't check for updates: {e}")) };
                    }
                },
                Ev::UpdateInstalled(r) => {
                    let tag = self.upd_release.as_ref().map(|r| r.tag.clone()).unwrap_or_default();
                    self.upd_stage = match r {
                        Ok(()) => selfupdate::Stage::Ready,
                        Err(e) => {
                            errlog::note(&format!("app update failed: {e}"));
                            selfupdate::Stage::Failed(e)
                        }
                    };
                    if self.upd_stage == selfupdate::Stage::Ready {
                        self.toast(ToastKind::Info, "⬆", format!("EQL Helper {tag} is ready"), vec!["Click ⬆ Restart to update, or it starts the next time you open the app".into()]);
                    }
                }
                Ev::CharLine(line) => {
                    self.char_line(&line);
                }
                Ev::TsRefresh(res) => {
                    self.ts_busy = false;
                    self.settings.ts_checked = history::now_secs();
                    self.save_settings();
                    match res {
                        Ok((n, v)) => {
                            let _ = std::fs::write(tsupdate::extra_path(), serde_json::to_string(&v).unwrap_or_default());
                            if n > 0 {
                                self.feed_dim(&format!("Tradeskills: {n} new recipe(s) found - they show after the next restart"));
                            }
                        }
                        Err(e) => self.feed_dim(&format!("Tradeskill check failed: {e}")),
                    }
                }
                Ev::SpellLine(body) => {
                    self.spell_line(&body);
                }
                Ev::NpcLine(body) => {
                    self.npc_line(&body);
                }
                Ev::CharStats(s) => {
                    self.chr = Arc::new(*s);
                    self.char_loading = false;
                }
                Ev::Lockout(line) => {
                    self.lockout_line(&line);
                }
                Ev::Combat(line) => {
                    if let Some(t) = lockouts::log_time(&line) {
                        let body = line.split_once("] ").map(|x| x.1).unwrap_or("");
                        let me = if self.chr.name.is_empty() { self.settings.character.clone() } else { self.chr.name.clone() };
                        if self.combat.zone.is_empty() {
                            if let Some(z) = &self.current_zone {
                                self.combat.zone = game::clean_zone(&game::split_zone(z).0);
                            }
                        }
                        self.combat.feed(t, body, &me);
                    }
                }
                Ev::Stack(line) => {
                    if let Some(t) = lockouts::log_time(&line) {
                        let body = line.split_once("] ").map(|x| x.1).unwrap_or("");
                        let me = if self.chr.name.is_empty() { self.settings.character.clone() } else { self.chr.name.clone() };
                        if let Some(e) = self.stacking.feed(t, body, &me) {
                            let what = if e.kind == "blocked" { "was blocked by" } else { "was overwritten by" };
                            let other = if e.other.is_empty() { "something".to_string() } else { e.other.clone() };
                            self.feed_dim(&format!("🔮 Your {} {what} {other} ({})", e.mine, e.target));
                        }
                    }
                }
                Ev::Looked(d) => self.on_lookup(d),
                Ev::StackRebuilt(st) => {
                    let n = st.events.len();
                    self.stacking.events = st.events;
                    self.stacking.casts = st.casts;
                    self.stacking.rev += 1;
                    self.stacking.save();
                    self.stack_ui.rebuilding = false;
                    self.settings.stack_built = true;
                    self.save_settings();
                    self.status = format!("Spell stacking read from your logs: {n} blocks and overwrites.");
                }
                Ev::CombatRebuilt(c) => {
                    let n = c.history.len();
                    // fights that finished while the logs were being read stay
                    let last = c.history.last().map(|f| f.end).unwrap_or(0);
                    let newer: Vec<combat::Fight> = self.combat.history.iter().filter(|f| f.start > last).cloned().collect();
                    self.combat.history = c.history;
                    self.combat.history.extend(newer);
                    if !self.settings.fight_dots_built {
                        self.settings.fight_dots_built = true;
                        self.save_settings();
                    }
                    self.combat.pet_owners.extend(c.pet_owners);
                    self.combat.replaced();
                    // keep your "count enemy pets" choices (encounters keep their ids across rebuilds)
                    if self.combat.zone.is_empty() {
                        self.combat.zone = c.zone;
                    }
                    self.combat.rev += 1;
                    self.combat.save();
                    self.combat_ui.rebuilding = false;
                    self.combat_ui.sel = None;
                    self.status = format!("Fight history rebuilt from your logs: {n} fights.");
                }
                Ev::Drop(line) => {
                    if self.drops.line(&line) {
                        self.drops_dirty = true;
                    }
                }
                Ev::Shutdown(n) => {
                    let now = history::now_secs();
                    // old warnings (from before you logged in) don't matter
                    if n.at + 60 >= now {
                        let new = self.shutdown.as_ref().map(|o| o.what != n.what || (o.at - n.at).abs() > 90).unwrap_or(true);
                        let mine = match &n.what {
                            shutdown::What::Zone(z) => crate::game::clean_zone(self.current_zone.as_deref().unwrap_or("")).to_lowercase().contains(&z.to_lowercase()),
                            _ => true,
                        };
                        if new && mine {
                            let what = match &n.what {
                                shutdown::What::Server => "The server is going down".to_string(),
                                shutdown::What::ThisZone => "This zone is shutting down".to_string(),
                                shutdown::What::Zone(z) => format!("{z} is restarting"),
                            };
                            alert::popup(format!("⏳ {what}"), format!("in {}", shutdown::countdown(n.at - now)));
                        }
                        self.shutdown = Some(n);
                    }
                }
                Ev::Faction(f, h) => {
                    let e = self.fac_live.entry(f).or_insert((0, 0, 0, None));
                    match h {
                        factions::Hit::Adjusted(n) => {
                            e.0 += n;
                            if n >= 0 { e.1 += 1 } else { e.2 += 1 }
                        }
                        factions::Hit::Better => e.1 += 1,
                        factions::Hit::Worse => e.2 += 1,
                        factions::Hit::Maxed => e.3 = Some(true),
                        factions::Hit::Bottomed => e.3 = Some(false),
                    }
                }
                Ev::Zone(raw) => {
                    // EQL difficulty (1-4) is part of the name but not a different zone
                    let (base, diff) = game::split_zone(&raw);
                    let z = eql_quest_finder::merge_zone(&base).0;
                    let tier = game::zone_tier(&raw, diff);
                    let diff_changed = diff != self.zone_diff || tier != self.zone_tier;
                    self.zone_diff = diff;
                    self.zone_tier = tier.clone();
                    let tier_txt = tier.as_ref().map(|t| format!(" ({t})")).unwrap_or_default();
                    let same = self.current_zone.as_deref().map(|c| game::same_zone(c, &z)).unwrap_or(false);
                    if same && diff_changed {
                        self.feed_dim(&format!("{z}: difficulty {}{tier_txt}", diff.map(|d| d.to_string()).unwrap_or_else(|| "normal".into())));
                    }
                    if !same {
                        let n = self.zone_needs(&z).len();
                        let dt = format!("{}{tier_txt}", diff.map(|d| format!(" (difficulty {d})")).unwrap_or_default());
                        self.feed_dim(&format!("Entered {z}{dt}{}", if n > 0 { format!(" - {n} quest item(s) needed here") } else { String::new() }));
                        self.current_zone = Some(z.clone());
                        self.scroll_to_zone = true;
                        self.settings.last_zone = z.clone();
                        self.save_settings();
                        let needs = self.zone_needs(&z);
                        let names: Vec<String> = needs.iter().take(4).map(|n| n.item.clone()).collect();
                        let mut lines = vec![if needs.is_empty() { "Nothing left to collect here".to_string() } else { format!("{} quest item(s) needed here", needs.len()) }];
                        if !names.is_empty() {
                            lines.push(format!("{}{}", names.join(", "), if needs.len() > 4 { ", ..." } else { "" }));
                        }
                        let brief = self.make_briefing(&z);
                        let use_brief = self.settings.briefing && self.settings.overlay_on;
                        if use_brief {
                            self.briefing = Some((format!("{z}{dt}"), Instant::now(), brief));
                        } else {
                            self.toast(ToastKind::Info, "📍", format!("{z}{dt}"), lines);
                        }
                        let here: Vec<Fetch> = self.all_fetches(true).into_iter().filter(|f| f.zone.as_deref().map(|fz| game::same_zone(fz, &z)).unwrap_or(false)).collect();
                        if !here.is_empty() && !use_brief {
                            let mut l: Vec<String> = here.iter().take(3).map(|f| format!("{} - from {}", f.item, f.from.join(", "))).collect();
                            if let Some(n) = here[0].npc.as_ref() {
                                l.push(format!("for {} ({})", n, here[0].quest));
                            }
                            self.toast(ToastKind::Storage, "🏦", "Hand-in here - get these out of storage".into(), l);
                        }
                        let risky: Vec<String> = needs
                            .iter()
                            .filter(|n| !n.from_checklist && self.lf_warn(&n.item).map(|w| w.starts_with('⚠')).unwrap_or(false))
                            .map(|n| n.item.clone())
                            .collect();
                        if !risky.is_empty() && self.zone_warned.insert(game::zone_key(&z)) {
                            self.problem(
                                format!("Loot filter would sell {} item(s) you need here", risky.len()),
                                vec![risky.join(", "), "Fix it in the loot window's Edit Filters before you loot".into()],
                            );
                        }
                    }
                }
                Ev::Sold(raw, res, who, merchant, qty) => {
                    let quest = res.is_questy() && !res.reward_only();
                    if !quest {
                        if self.settings.log_all_loot {
                            self.feed_loot(&format!("Sold {raw} to {merchant} (not a quest item)"));
                        }
                        continue;
                    }
                    {
                        let mut h = self.history.lock().unwrap_or_else(|e| e.into_inner());
                        if merchant.contains("auto-sell") {
                            // looted and sold in one go from the loot window
                            h.record(&raw, &who, &res, true);
                        }
                        h.record_sale(&raw, &res, qty);
                        h.save();
                    }
                    self.rebuild_history_rows();
                    let k = checklist::norm(&res.item);
                    {
                        let mut left = qty.max(1);
                        for table in [&mut self.loot_where, &mut self.inv_where] {
                            if let Some(v) = table.get_mut(&k) {
                                for e in v.iter_mut().filter(|e| e.1 == Place::Carried) {
                                    let t = e.2.min(left);
                                    e.2 -= t;
                                    left -= t;
                                }
                            }
                        }
                    }
                    if let Some(c) = self.loot_since_scan.get_mut(&k) {
                        *c = c.saturating_sub(qty);
                    } else if let Some(c) = self.inv_have.get_mut(&k) {
                        *c = c.saturating_sub(qty);
                    }
                    let was_on = !self.is_ignored(&res.item);
                    let muted_now = self.settings.mute_sold && was_on;
                    if muted_now {
                        self.settings.ignored.push(k.clone());
                        self.settings.ignored.sort();
                        self.settings.ignored.dedup();
                        self.save_settings();
                    }
                    let nq = res.quests.len();
                    let first_q = res.quests.first().map(|q| format!(" (e.g. {})", q.title)).unwrap_or_default();
                    let tail = if muted_now { " - alerts turned off for it" } else { "" };
                    self.feed_loot(&format!("Sold {qty} {raw} to {merchant}: used in {nq} quest(s){first_q}{tail}"));
                    let still_need = self.needed_by(&res.item);
                    let have_left = self.holding(&res.item);
                    if !still_need.is_empty() && have_left < self.need_of(&res.item) {
                        let how = if merchant.contains("auto-sell") { "Your loot filter auto-sold" } else { "You sold" };
                        let mut lines: Vec<String> = still_need.iter().take(2).map(|n| format!("still needed for {n}")).collect();
                        if merchant.contains("auto-sell") {
                            lines.push("Change it in the loot window's Edit Filters".into());
                        } else {
                            lines.push("Buy it back from the merchant if you can".into());
                        }
                        self.problem(format!("{how} {}", res.item), lines);
                    } else {
                        let note = if !still_need.is_empty() { format!("you still have {have_left}") } else { "no unfinished quest needs it".into() };
                        self.toast(ToastKind::Info, "💰", format!("Sold {}", res.item), vec![note]);
                    }
                    let character = if who.is_empty() { "sold".to_string() } else { who };
                    let inv = InvRow { character, item: raw.clone(), location: format!("SOLD to {merchant}"), count: qty.to_string() };
                    self.add_fresh(rows_for(&inv, &res));
                    if self.settings.popup {
                        // silent: no chime for sales
                        let body = if muted_now {
                            format!("Used in {nq} quest(s){first_q}. Alerts are now off for it - tick its Alert box to turn them back on.")
                        } else {
                            format!("Used in {nq} quest(s){first_q}.")
                        };
                        alert::popup(format!("Sold a quest item: {}", res.item), body);
                    }
                }
                Ev::GameTime(wd, hr, date, t) => {
                    let first = !self.settings.clock.synced;
                    self.settings.clock.observe(wd, hr, date, t);
                    self.save_settings();
                    if first {
                        self.feed_dim(&format!("Game clock synced: {}", self.settings.clock.format(gameclock::now())));
                    }
                }
                Ev::Unrecognized(line) => {
                    if self.settings.log_all_loot {
                        self.feed_dim(&format!("Unrecognized storage line (please send it to Claude): {line}"));
                    }
                }
                Ev::Error(s) => {
                    self.busy = false;
                    self.cancel = None;
                    self.progress = None;
                    self.status = s;
                }
            }
        }
    }
}
