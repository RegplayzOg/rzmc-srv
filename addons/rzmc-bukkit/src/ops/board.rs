use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use pumpkin_core::world::bossbar::{Bossbar, BossbarColor, BossbarDivisions, BossbarFlags};
use pumpkin_core::world::scoreboard::{CollisionRule, NameTagVisibility, ScoreboardObjective, Team};
use pumpkin_util::text::color::NamedColor;
use pumpkin_data::scoreboard::ScoreboardDisplaySlot;
use pumpkin_protocol::java::client::play::RenderType;
use uuid::Uuid;

use super::Table;
use crate::codec::*;
use crate::facade::{PumpkinFacade, component};

struct Bar {
    bar: Bossbar,
    players: HashSet<Uuid>,
}

static BARS: LazyLock<Mutex<HashMap<String, Bar>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn color_of(name: &str) -> BossbarColor {
    match name.to_ascii_uppercase().as_str() {
        "PINK" => BossbarColor::Pink,
        "BLUE" => BossbarColor::Blue,
        "RED" => BossbarColor::Red,
        "GREEN" => BossbarColor::Green,
        "YELLOW" => BossbarColor::Yellow,
        "PURPLE" => BossbarColor::Purple,
        _ => BossbarColor::White,
    }
}

fn division_of(name: &str) -> BossbarDivisions {
    match name {
        "SEGMENTED_6" => BossbarDivisions::Notches6,
        "SEGMENTED_10" => BossbarDivisions::Notches10,
        "SEGMENTED_12" => BossbarDivisions::Notches12,
        "SEGMENTED_20" => BossbarDivisions::Notches20,
        _ => BossbarDivisions::NoDivision,
    }
}

fn flags_of(s: &str) -> BossbarFlags {
    let mut f = BossbarFlags::empty();
    if s.contains("DARKEN_SKY") {
        f |= BossbarFlags::DARKEN_SKY;
    }
    if s.contains("PLAY_BOSS_MUSIC") {
        f |= BossbarFlags::DRAGON_BAR;
    }
    if s.contains("CREATE_FOG") {
        f |= BossbarFlags::CREATE_FOG;
    }
    f
}

fn hashed_uuid(a: &str, b: &str) -> Uuid {
    let mut h: u128 = 0xcbf2_9ce4_8422_2325_6c62_272e_07bb_0142;
    for byte in a.bytes().chain(std::iter::once(0)).chain(b.bytes()) {
        h ^= u128::from(byte);
        h = h.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    Uuid::from_u128(h)
}

fn build(a: &[String], first: usize, uuid: Uuid) -> Bossbar {
    let get = |i: usize| a.get(first + i).map_or("", String::as_str);
    let mut bar = Bossbar::new(component(if get(0).is_empty() { "\"\"" } else { get(0) }));
    bar.uuid = uuid;
    bar.health = get(1).parse().unwrap_or(1.0);
    bar.color = color_of(get(2));
    bar.division = division_of(get(3));
    bar.flags = flags_of(get(4));
    bar
}

fn all_worlds(f: &PumpkinFacade) -> Vec<std::sync::Arc<pumpkin_core::world::World>> {
    let mut seen: Vec<std::sync::Arc<pumpkin_core::world::World>> = Vec::new();
    for w in f.server.worlds.load().iter() {
        if !seen.iter().any(|s| std::sync::Arc::ptr_eq(&s.scoreboard, &w.scoreboard)) {
            seen.push(w.clone());
        }
    }
    seen
}

fn slot_of(name: &str) -> Option<ScoreboardDisplaySlot> {
    Some(match name {
        "PLAYER_LIST" => ScoreboardDisplaySlot::List,
        "SIDEBAR" => ScoreboardDisplaySlot::Sidebar,
        "BELOW_NAME" => ScoreboardDisplaySlot::BelowName,
        _ => return None,
    })
}

fn render_of(name: &str) -> RenderType {
    if name.eq_ignore_ascii_case("hearts") { RenderType::Hearts } else { RenderType::Integer }
}

fn named_color(name: &str) -> Option<NamedColor> {
    let n = name.to_ascii_lowercase();
    Some(match n.trim_matches(|c| c == '"' || c == '{' || c == '}') {
        "black" => NamedColor::Black,
        "dark_blue" => NamedColor::DarkBlue,
        "dark_green" => NamedColor::DarkGreen,
        "dark_aqua" => NamedColor::DarkAqua,
        "dark_red" => NamedColor::DarkRed,
        "dark_purple" => NamedColor::DarkPurple,
        "gold" => NamedColor::Gold,
        "gray" => NamedColor::Gray,
        "dark_gray" => NamedColor::DarkGray,
        "blue" => NamedColor::Blue,
        "green" => NamedColor::Green,
        "aqua" => NamedColor::Aqua,
        "red" => NamedColor::Red,
        "light_purple" => NamedColor::LightPurple,
        "yellow" => NamedColor::Yellow,
        "white" => NamedColor::White,
        _ => return None,
    })
}

fn visibility_of(s: &str) -> NameTagVisibility {
    match s {
        "NEVER" => NameTagVisibility::Never,
        "FOR_OTHER_TEAMS" => NameTagVisibility::HideForOtherTeams,
        "FOR_OWN_TEAM" => NameTagVisibility::HideForOwnTeam,
        _ => NameTagVisibility::Always,
    }
}

fn collision_of(s: &str) -> CollisionRule {
    match s {
        "NEVER" => CollisionRule::Never,
        "FOR_OTHER_TEAMS" => CollisionRule::PushOtherTeams,
        "FOR_OWN_TEAM" => CollisionRule::PushOwnTeam,
        _ => CollisionRule::Always,
    }
}

fn arg(a: &[String], i: usize) -> &str {
    a.get(i).map_or("", String::as_str)
}

fn comp(a: &[String], i: usize) -> pumpkin_util::text::TextComponent {
    let s = arg(a, i);
    component(if s.is_empty() { "\"\"" } else { s })
}

pub fn register(t: &mut Table) {
    t.named("scoreboard.team.add", |f, a| {
        let name = a.first()?.clone();
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock() {
                sb.add_team(&w, Team { name: name.clone(), display_name: component("\"\""), options: 0, nametag_visibility: NameTagVisibility::Always, collision_rule: CollisionRule::Always, color: None, death_message_visibility: NameTagVisibility::Always, player_prefix: component("\"\""), player_suffix: component("\"\""), players: Vec::new() });
            }
        }
        ret_unit()
    });
    t.named("scoreboard.team.remove", |f, a| {
        let name = a.first()?;
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock() {
                sb.remove_team(&w, name);
            }
        }
        ret_unit()
    });
    t.named("scoreboard.team.update", |f, a| {
        let name = a.first()?;
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock()
                && let Some(mut team) = sb.get_team(name).cloned()
            {
                team.display_name = comp(a, 1);
                team.player_prefix = comp(a, 2);
                team.player_suffix = comp(a, 3);
                team.color = named_color(arg(a, 4));
                let mut options = 0i8;
                if arg(a, 5) == "true" {
                    options |= 0x01;
                }
                if arg(a, 6) == "true" {
                    options |= 0x02;
                }
                team.options = options;
                sb.update_team(&w, team);
            }
        }
        ret_unit()
    });
    t.named("scoreboard.team.entry", |f, a| {
        let name = a.first()?;
        let entry = a.get(1)?;
        let add = arg(a, 2) == "add";
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock() {
                if add {
                    sb.add_player_to_team(&w, name, entry.clone());
                } else {
                    sb.remove_player_from_team(&w, name, entry);
                }
            }
        }
        ret_unit()
    });
    t.named("scoreboard.team.option", |f, a| {
        let name = a.first()?;
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock()
                && let Some(mut team) = sb.get_team(name).cloned()
            {
                match arg(a, 1) {
                    "NAME_TAG_VISIBILITY" => team.nametag_visibility = visibility_of(arg(a, 2)),
                    "COLLISION_RULE" => team.collision_rule = collision_of(arg(a, 2)),
                    _ => continue,
                }
                sb.update_team(&w, team);
            }
        }
        ret_unit()
    });
    t.named("player.scoreboard", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let js = pumpkin_core::entity::player::JavaPlayer(&p);
        if arg(a, 1) == "main" {
            js.reset_scoreboard();
        } else {
            js.set_scoreboard(Some(pumpkin_core::world::scoreboard::Scoreboard::new()));
        }
        ret_unit()
    });
    t.named("player.bossbar", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let uuid = hashed_uuid(&p.gameprofile.id.to_string(), a.get(1)?);
        match a.get(2)?.as_str() {
            "add" => p.send_bossbar(&build(a, 3, uuid)),
            "update" => {
                let bar = build(a, 3, uuid);
                p.update_bossbar_title(&uuid, bar.title.clone());
                p.update_bossbar_health(&uuid, bar.health);
                p.update_bossbar_style(&uuid, bar.color, bar.division);
                p.update_bossbar_flags(&uuid, bar.flags);
            }
            "remove" => p.remove_bossbar(uuid),
            _ => return None,
        }
        ret_unit()
    });
    t.named("bossbar.update", |f, a| {
        let id = a.first()?.clone();
        let mut bars = BARS.lock().ok()?;
        let entry = bars.entry(id).or_insert_with(|| Bar { bar: Bossbar::new(component("\"\"")), players: HashSet::new() });
        let uuid = entry.bar.uuid;
        let fresh = build(a, 1, uuid);
        let visible = a.get(6).is_none_or(|v| v != "false");
        entry.bar = fresh.clone();
        for pid in &entry.players {
            if let Some(p) = f.player(*pid) {
                if visible {
                    p.remove_bossbar(uuid);
                    p.send_bossbar(&fresh);
                } else {
                    p.remove_bossbar(uuid);
                }
            }
        }
        ret_unit()
    });
    t.named("bossbar.player", |f, a| {
        let id = a.first()?.clone();
        let pid = Uuid::parse_str(a.get(1)?).ok()?;
        let mut bars = BARS.lock().ok()?;
        let entry = bars.get_mut(&id)?;
        let p = f.player(pid);
        if a.get(2).is_some_and(|s| s == "add") {
            if entry.players.insert(pid)
                && let Some(p) = p
            {
                p.send_bossbar(&entry.bar);
            }
        } else if entry.players.remove(&pid)
            && let Some(p) = p
        {
            p.remove_bossbar(entry.bar.uuid);
        }
        ret_unit()
    });
    t.named("bossbar.remove", |f, a| {
        let removed = BARS.lock().ok()?.remove(a.first()?)?;
        for pid in removed.players {
            if let Some(p) = f.player(pid) {
                p.remove_bossbar(removed.bar.uuid);
            }
        }
        ret_unit()
    });
    t.named("scoreboard.objective.add", |f, a| {
        let name = a.first()?.clone();
        let criteria = a.get(1)?.clone();
        let display = component(a.get(2).map_or("\"\"", String::as_str));
        let render = render_of(a.get(3).map_or("", String::as_str));
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock() {
                sb.add_objective(&w, ScoreboardObjective::new(name.clone(), display.clone(), render, None, pumpkin_core::world::scoreboard::ObjectiveCriterion::parse(&criteria).unwrap_or(pumpkin_core::world::scoreboard::ObjectiveCriterion::Dummy)));
            }
        }
        ret_unit()
    });
    t.named("scoreboard.objective.remove", |f, a| {
        let name = a.first()?;
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock() {
                sb.remove_objective(&w, name);
            }
        }
        ret_unit()
    });
    t.named("scoreboard.objective.display", |f, a| {
        let name = a.first()?;
        let display = component(a.get(1).map_or("\"\"", String::as_str));
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock()
                && let Some(mut o) = sb.get_objective(name).cloned()
            {
                o.display_name = display.clone();
                sb.update_objective(&w, o);
            }
        }
        ret_unit()
    });
    t.named("scoreboard.objective.render", |f, a| {
        let name = a.first()?;
        let render = render_of(a.get(1).map_or("", String::as_str));
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock()
                && let Some(mut o) = sb.get_objective(name).cloned()
            {
                o.render_type = render;
                sb.update_objective(&w, o);
            }
        }
        ret_unit()
    });
    t.named("scoreboard.score.set", |f, a| {
        let objective = a.first()?;
        let entry = a.get(1)?;
        let value: i32 = a.get(2)?.parse().ok()?;
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock()
                && sb.get_objective(objective).is_some()
            {
                sb.set_score_value(&w, entry.clone(), objective.clone(), value);
            }
        }
        ret_unit()
    });
    t.named("scoreboard.score.reset", |f, a| {
        let entry = a.first()?;
        let objective = a.get(1).map_or("", String::as_str);
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock() {
                if objective.is_empty() {
                    sb.reset_scores_for_entity(&w, entry);
                } else {
                    sb.remove_score(&w, entry, objective);
                }
            }
        }
        ret_unit()
    });
    t.named("scoreboard.score.get", |f, a| {
        let objective = a.first()?;
        let entry = a.get(1)?;
        let w = all_worlds(f).into_iter().next()?;
        let v = w.scoreboard.lock().ok()?.get_score_value(entry, objective);
        Some(v.map(|n| n.to_string()).unwrap_or_default())
    });
    t.named("scoreboard.slot", |f, a| {
        let slot = slot_of(a.first()?)?;
        let objective = a.get(1).map_or("", String::as_str);
        for w in all_worlds(f) {
            if let Ok(mut sb) = w.scoreboard.lock() {
                if objective.is_empty() {
                    sb.clear_display_objective(&w, slot);
                } else if sb.get_objective(objective).is_some() {
                    sb.set_display_objective(&w, slot, Some(objective));
                }
            }
        }
        ret_unit()
    });
}
