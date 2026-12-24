// Simple, friendly bots so solo players can enjoy every mode.
use crate::content::*;
use crate::draw::{DrawPhase, StrokeRec};
use crate::mafia::Phase as MafiaPhase;
use crate::model::*;
use crate::phone::PhonePhase;
use crate::room::{Game, Room};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct BotPlan {
    pub next_at: i64,
    pub stage: u32,
    pub done: bool,
    pub strokes: Vec<Stroke>,
    pub next_stroke_at: i64,
    pub guess_at: i64,
    pub wrong_at: i64,
    pub wrong_done: bool,
}

fn pick(rng: &mut Rng, v: &[u32]) -> Option<u32> {
    if v.is_empty() {
        None
    } else {
        Some(v[rng.below(v.len())])
    }
}

pub fn tick_bots(room: &mut Room, now: i64) {
    let key = match room.game.as_ref() {
        None => {
            room.bot_plan.clear();
            return;
        }
        Some(Game::Mafia(g)) => format!("m:{}:{}", g.phase as u8, g.phase_seq),
        Some(Game::Draw(g)) => format!("d:{}", g.phase_seq),
        Some(Game::Phone(g)) => format!("p:{}", g.phase_seq),
    };
    if key != room.bot_phase_key {
        room.bot_phase_key = key;
        room.bot_plan.clear();
    }
    let mode = match room.game.as_ref() {
        Some(Game::Mafia(_)) => 0,
        Some(Game::Draw(_)) => 1,
        Some(Game::Phone(_)) => 2,
        None => return,
    };
    match mode {
        0 => tick_mafia(room, now),
        1 => tick_draw(room, now),
        _ => tick_phone(room, now),
    }
}

fn tick_mafia(room: &mut Room, now: i64) {
    let rem = room.remaining_ms.max(1);
    let names: HashMap<u32, String> = room.players.iter().map(|p| (p.id, p.name.clone())).collect();
    let bots: Vec<(u32, String)> = room.players.iter().filter(|p| p.is_bot && p.connected && !p.inactive).map(|p| (p.id, p.name.clone())).collect();
    for (id, _) in &bots {
        room.bot_plan.entry(*id).or_insert_with(|| {
            let mut pl = BotPlan::default();
            pl.next_at = now + 60 + room.rng.range(0, (rem / 3).max(50));
            pl
        });
    }
    let Some(Game::Mafia(g)) = room.game.as_mut() else { return };
    let phase = g.phase;
    for (id, name) in &bots {
        let id = *id;
        let Some(bp) = g.player(id).cloned() else { continue };
        if !bp.alive {
            continue;
        }
        match phase {
            MafiaPhase::Night => {
                let Some(pl) = room.bot_plan.get_mut(&id) else { continue };
                if pl.done || now < pl.next_at {
                    continue;
                }
                pl.done = true;
                let (allowed, can_ignite) = g.allowed_targets_for(id);
                // Mafia members first agree on a shared Night kill target.
                let mut mafia_target: Option<u32> = None;
                if bp.role.is_mafia() {
                    let living_non_mafia: Vec<u32> = g.players.iter().filter(|p| p.alive && !p.role.is_mafia()).map(|p| p.id).collect();
                    let existing = g.mafia_bot_target.filter(|t| living_non_mafia.contains(t));
                    let t = existing.or_else(|| pick(&mut room.rng, &living_non_mafia));
                    g.mafia_bot_target = t;
                    mafia_target = t;
                    if let Some(t) = t {
                        let _ = g.submit_mafia_vote(id, Some(t));
                    }
                }
                match bp.role {
                    Role::Mafioso | Role::Godfather => {}
                    Role::Consigliere | Role::Framer | Role::MafiaRoleblocker => {
                        if let Some(t) = pick(&mut room.rng, &allowed) {
                            let _ = g.submit_night_action(id, Some(t), None);
                        }
                    }
                    Role::Janitor => {
                        if bp.janitor_left > 0 {
                            if let Some(t) = mafia_target.filter(|t| allowed.contains(t)) {
                                let _ = g.submit_night_action(id, Some(t), None);
                            }
                        }
                    }
                    Role::Detective | Role::Doctor | Role::Bodyguard | Role::Tracker | Role::Watcher | Role::TownRoleblocker | Role::SerialKiller => {
                        if let Some(t) = pick(&mut room.rng, &allowed) {
                            let _ = g.submit_night_action(id, Some(t), None);
                        }
                    }
                    Role::Vigilante => {
                        if bp.shots_left > 0 && room.rng.chance(0.65) {
                            if let Some(t) = pick(&mut room.rng, &allowed) {
                                let _ = g.submit_night_action(id, Some(t), None);
                            }
                        }
                    }
                    Role::Arsonist => {
                        if can_ignite && room.rng.chance(0.6) {
                            let _ = g.submit_night_action(id, None, Some("ignite"));
                        } else if let Some(t) = pick(&mut room.rng, &allowed) {
                            let _ = g.submit_night_action(id, Some(t), None);
                        }
                    }
                    _ => {}
                }
            }
            MafiaPhase::Discussion => {
                let living_others: Vec<(u32, String)> = g
                    .players
                    .iter()
                    .filter(|p| p.alive && p.id != id)
                    .map(|p| (p.id, names.get(&p.id).cloned().unwrap_or_default()))
                    .collect();
                let Some(pl) = room.bot_plan.get_mut(&id) else { continue };
                if pl.stage >= 3 || now < pl.next_at {
                    continue;
                }
                if living_others.is_empty() {
                    continue;
                }
                let (_, other_name) = &living_others[room.rng.below(living_others.len())];
                let text = if room.rng.chance(0.78) {
                    let tpl = BOT_ACCUSATIONS[room.rng.below(BOT_ACCUSATIONS.len())];
                    tpl.replace("{x}", other_name)
                } else {
                    BOT_CHATTER[room.rng.below(BOT_CHATTER.len())].to_string()
                };
                let _ = name;
                g.chat.push(ChatMsg::chat(id, name.clone(), text, "public"));
                if g.chat.len() > 120 {
                    let extra = g.chat.len() - 120;
                    g.chat.drain(0..extra);
                }
                pl.stage += 1;
                pl.next_at = now + (rem / 7).max(100) + room.rng.range(0, (rem / 7).max(1));
            }
            MafiaPhase::Voting => {
                let Some(pl) = room.bot_plan.get_mut(&id) else { continue };
                if pl.done || now < pl.next_at {
                    continue;
                }
                pl.done = true;
                let living_others: Vec<u32> = g.players.iter().filter(|p| p.alive && p.id != id).map(|p| p.id).collect();
                let target: Option<u32> = if bp.role.is_mafia() {
                    let non_mafia: Vec<u32> = g.players.iter().filter(|p| p.alive && !p.role.is_mafia()).map(|p| p.id).collect();
                    pick(&mut room.rng, &non_mafia)
                } else if room.rng.chance(0.12) {
                    None
                } else {
                    pick(&mut room.rng, &living_others)
                };
                let _ = g.submit_day_vote(id, target);
            }
            MafiaPhase::Ended => {}
        }
    }
}

fn tick_draw(room: &mut Room, now: i64) {
    let rem = room.remaining_ms.max(1);
    let names: HashMap<u32, String> = room.players.iter().map(|p| (p.id, p.name.clone())).collect();
    let bots: Vec<(u32, String)> = room.players.iter().filter(|p| p.is_bot && p.connected && !p.inactive).map(|p| (p.id, p.name.clone())).collect();
    for (id, _) in &bots {
        room.bot_plan.entry(*id).or_default();
    }
    let mut dirty = false;
    let Some(Game::Draw(g)) = room.game.as_mut() else { return };
    match g.phase {
        DrawPhase::Choosing => {
            let drawer = g.drawer;
            if bots.iter().any(|(id, _)| *id == drawer) {
                if let Some(pl) = room.bot_plan.get_mut(&drawer) {
                    if pl.next_at == 0 {
                        pl.next_at = now + 60 + room.rng.range(0, (rem / 2).max(40));
                    }
                    if !pl.done && now >= pl.next_at {
                        let idx = room.rng.below(g.choices.len().max(1)) as u8;
                        if g.choose(drawer, idx, &mut room.rng, &names).is_ok() {
                            room.phase_ms = g.phase_ms;
                            room.remaining_ms = g.phase_ms;
                            pl.done = true;
                            dirty = true;
                        }
                    }
                }
            }
        }
        DrawPhase::Drawing => {
            let drawer = g.drawer;
            if bots.iter().any(|(id, _)| *id == drawer) {
                if let Some(pl) = room.bot_plan.get_mut(&drawer) {
                    if pl.stage == 0 {
                        pl.strokes = random_drawing(&mut room.rng, 7);
                        pl.stage = 1;
                        pl.next_stroke_at = now + (rem / 12).max(30);
                    }
                    if pl.stage == 1 && now >= pl.next_stroke_at {
                        if let Some(s) = pl.strokes.pop() {
                            if g.strokes.len() < 700 {
                                g.strokes.push(StrokeRec { owner: drawer, stroke: s });
                                g.stroke_seq += 1;
                                dirty = true;
                            }
                            pl.next_stroke_at = now + (rem / 14).max(25);
                        }
                    }
                }
            }
            for (id, name) in &bots {
                let id = *id;
                if id == drawer || g.guessed.contains(&id) {
                    continue;
                }
                let Some(pl) = room.bot_plan.get_mut(&id) else { continue };
                if pl.guess_at == 0 {
                    let frac = 0.18 + (room.rng.below(68) as f32) / 100.0;
                    pl.guess_at = now + ((rem as f64) * frac as f64) as i64;
                    pl.wrong_at = if room.rng.chance(0.55) { now + ((rem as f64) * frac as f64 * 0.45) as i64 } else { i64::MAX };
                }
                if !pl.wrong_done && now >= pl.wrong_at {
                    pl.wrong_done = true;
                    let wrong = DRAW_WORDS[room.rng.below(DRAW_WORDS.len())];
                    if !g.word.is_empty() && normalize_guess(wrong) != normalize_guess(&g.word) {
                        g.handle_chat(id, name, wrong, &names, &mut room.rng);
                        dirty = true;
                    }
                }
                if now >= pl.guess_at && !g.word.is_empty() {
                    let frac_left = (room.remaining_ms.max(0) as f32) / (room.phase_ms.max(1) as f32);
                    g.accept_guess_at(id, name, &names, frac_left);
                    dirty = true;
                    if let Some(pl) = room.bot_plan.get_mut(&id) {
                        pl.guess_at = i64::MAX;
                    }
                    if g.phase == DrawPhase::RoundEnd {
                        room.phase_ms = g.phase_ms;
                        room.remaining_ms = g.phase_ms;
                    }
                }
            }
        }
        DrawPhase::RoundEnd | DrawPhase::Ended => {}
    }
    if dirty {
        room.dirty = true;
    }
}

fn tick_phone(room: &mut Room, now: i64) {
    let rem = room.remaining_ms.max(1);
    let names: HashMap<u32, String> = room.players.iter().map(|p| (p.id, p.name.clone())).collect();
    let bots: Vec<(u32, String)> = room.players.iter().filter(|p| p.is_bot && p.connected && !p.inactive).map(|p| (p.id, p.name.clone())).collect();
    for (id, _) in &bots {
        room.bot_plan.entry(*id).or_insert_with(|| {
            let mut pl = BotPlan::default();
            pl.next_at = now + 60 + room.rng.range(0, (rem * 55 / 100).max(50));
            pl
        });
    }
    let mut all_done = false;
    if let Some(Game::Phone(g)) = room.game.as_mut() {
        if g.phase == PhonePhase::Step {
            let kind = g.current_kind();
            for (id, _) in &bots {
                let Some(pl) = room.bot_plan.get(id) else { continue };
                if now < pl.next_at || g.submitted.contains(id) {
                    continue;
                }
                match kind {
                    "prompt" => {
                        let t = PHONE_PROMPTS[room.rng.below(PHONE_PROMPTS.len())];
                        let _ = g.submit_text(*id, t, &names);
                    }
                    "describe" => {
                        let t = BOT_DRAW_DESCRIPTIONS[room.rng.below(BOT_DRAW_DESCRIPTIONS.len())];
                        let _ = g.submit_text(*id, t, &names);
                    }
                    _ => {
                        let n = 4 + room.rng.below(3);
                        let strokes = random_drawing(&mut room.rng, n);
                        g.force_drawing(*id, strokes, &names);
                    }
                }
            }
            all_done = g.all_submitted();
        }
    }
    if all_done {
        room.phone_advance_step();
    }
}
