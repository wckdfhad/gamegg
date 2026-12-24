// Pure, clock-injected Room state machine (no std::net, std::thread, or std::time::Instant).
use crate::bots::{tick_bots, BotPlan};
use crate::content::*;
use crate::draw::*;
use crate::mafia::*;
use crate::model::*;
use crate::phone::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const IDLE_MS: i64 = 1_000_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub id: u32,
    pub name: String,
    pub avatar: Avatar,
    pub ready: bool,
    pub is_bot: bool,
    pub token: String,
    pub conn_id: Option<u64>,
    pub connected: bool,
    pub inactive: bool,
    pub disconnect_at: Option<i64>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct MafiaRt {
    pub g: MafiaGame,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DrawRt {
    pub g: DrawGame,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PhoneRt {
    pub g: PhoneGame,
}

impl std::ops::Deref for MafiaRt {
    type Target = MafiaGame;
    fn deref(&self) -> &MafiaGame {
        &self.g
    }
}
impl std::ops::DerefMut for MafiaRt {
    fn deref_mut(&mut self) -> &mut MafiaGame {
        &mut self.g
    }
}
impl std::ops::Deref for DrawRt {
    type Target = DrawGame;
    fn deref(&self) -> &DrawGame {
        &self.g
    }
}
impl std::ops::DerefMut for DrawRt {
    fn deref_mut(&mut self) -> &mut DrawGame {
        &mut self.g
    }
}
impl std::ops::Deref for PhoneRt {
    type Target = PhoneGame;
    fn deref(&self) -> &PhoneGame {
        &self.g
    }
}
impl std::ops::DerefMut for PhoneRt {
    fn deref_mut(&mut self) -> &mut PhoneGame {
        &mut self.g
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Game {
    Mafia(MafiaRt),
    Draw(DrawRt),
    Phone(PhoneRt),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Room {
    pub code: String,
    pub host: u32,
    pub mode: String,
    pub cfg: RoomConfig,
    pub players: Vec<Player>,
    pub chat: Vec<ChatMsg>,
    pub next_id: u32,
    pub game: Option<Game>,
    pub paused: Option<String>,
    pub auto_paused: bool,
    pub remaining_ms: i64,
    pub phase_ms: i64,
    pub speed: f64,
    pub rng: Rng,
    pub dirty: bool,
    pub bot_plan: HashMap<u32, BotPlan>,
    pub bot_phase_key: String,
    pub sync_seq: u32,
    pub last_tick_ms: i64,
}

impl Room {
    pub fn new(code: String, speed: f64, rng: Rng, now_ms: i64) -> Room {
        Room {
            code,
            host: 0,
            mode: "mafia".into(),
            cfg: RoomConfig::default(),
            players: Vec::new(),
            chat: Vec::new(),
            next_id: 0,
            game: None,
            paused: None,
            auto_paused: false,
            remaining_ms: 0,
            phase_ms: 1,
            speed,
            rng,
            dirty: true,
            bot_plan: HashMap::new(),
            bot_phase_key: String::new(),
            sync_seq: 0,
            last_tick_ms: now_ms,
        }
    }

    // ------------------------------------------------------------- helpers
    pub fn player(&self, id: u32) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }
    pub fn player_mut(&mut self, id: u32) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == id)
    }
    pub fn player_by_conn(&self, conn_id: u64) -> Option<&Player> {
        self.players.iter().find(|p| p.conn_id == Some(conn_id))
    }
    pub fn names_map(&self) -> HashMap<u32, String> {
        self.players.iter().map(|p| (p.id, p.name.clone())).collect()
    }
    pub fn scale_ms(&self, base: i64) -> i64 {
        ((base as f64) * self.speed).round().max(12.0) as i64
    }
    pub fn online_ids(&self) -> HashSet<u32> {
        self.players.iter().filter(|p| p.connected && !p.inactive).map(|p| p.id).collect()
    }
    pub fn offline_ids(&self) -> HashSet<u32> {
        self.players.iter().filter(|p| !p.connected || p.inactive).map(|p| p.id).collect()
    }
    pub fn in_lobby(&self) -> bool {
        self.game.is_none()
    }
    pub fn game_finished(&self) -> bool {
        match &self.game {
            None => false,
            Some(Game::Mafia(g)) => g.finished,
            Some(Game::Draw(g)) => g.phase == DrawPhase::Ended,
            Some(Game::Phone(g)) => g.phase == PhonePhase::Ended,
        }
    }
    pub fn game_running(&self) -> bool {
        self.game.is_some() && !self.game_finished()
    }
    pub fn game_mode(&self) -> Option<&'static str> {
        match &self.game {
            None => None,
            Some(Game::Mafia(_)) => Some("mafia"),
            Some(Game::Draw(_)) => Some("draw"),
            Some(Game::Phone(_)) => Some("phone"),
        }
    }
    pub fn mode_label(mode: &str) -> &'static str {
        match mode {
            "mafia" => "Mafia",
            "draw" => "Draw & Guess",
            "phone" => "Telephone",
            _ => "Party chat",
        }
    }
    pub fn should_be_deleted(&self) -> bool {
        if self.in_lobby() {
            !self.players.iter().any(|p| !p.is_bot)
        } else {
            !self.players.iter().any(|p| !p.is_bot && (p.connected || (!p.inactive && p.disconnect_at.is_some())))
        }
    }

    pub fn sys_chat(&mut self, text: impl Into<String>, channel: &str) {
        self.chat.push(ChatMsg::system(text, channel));
        trim_chat(&mut self.chat);
        self.dirty = true;
    }

    pub fn has_active_timer(&self) -> bool {
        self.game_running()
            && self.paused.is_none()
            && self.remaining_ms < IDLE_MS
            && !matches!(&self.game, Some(Game::Phone(g)) if g.phase != PhonePhase::Step)
    }

    /// Advance `remaining_ms` up to `now` before handling a message so score calculations
    /// and timers reflect elapsed wall-clock time.
    pub fn sync_clock(&mut self, now: i64) {
        let dt = (now - self.last_tick_ms).max(0);
        self.last_tick_ms = now;
        if self.has_active_timer() {
            self.remaining_ms = (self.remaining_ms - dt).max(0);
        }
    }

    // ------------------------------------------------------------- host
    pub fn migrate_host(&mut self) {
        let cur_ok = self.player(self.host).map(|p| p.connected && !p.inactive && !p.is_bot).unwrap_or(false);
        if cur_ok {
            return;
        }
        let next = self.players.iter().find(|p| p.id != self.host && !p.is_bot && p.connected && !p.inactive).map(|p| p.id);
        if let Some(h) = next {
            self.host = h;
            if let Some(n) = self.player(h).map(|p| p.name.clone()) {
                self.sys_chat(format!("{} is now the host.", n), "party");
            }
            self.dirty = true;
        }
    }

    // ------------------------------------------------------------- connect
    pub fn disconnect(&mut self, pid: u32, now: i64) {
        let Some(p) = self.player(pid).cloned() else { return };
        if let Some(pm) = self.player_mut(pid) {
            pm.connected = false;
            pm.conn_id = None;
            pm.disconnect_at = Some(now);
        }
        if self.game_running() && self.paused.is_none() {
            self.paused = Some(format!("{} disconnected — waiting for them to reconnect", p.name));
            self.auto_paused = true;
        }
        if !p.is_bot {
            self.dirty = true;
        }
        self.migrate_host();
    }

    pub fn on_reconnected(&mut self, pid: u32, now: i64) {
        if let Some(pm) = self.player_mut(pid) {
            pm.connected = true;
            pm.inactive = false;
            pm.disconnect_at = None;
        }
        if self.game_running() && self.auto_paused {
            let all_back = self.players.iter().filter(|p| !p.is_bot).all(|p| p.connected);
            if all_back {
                self.paused = None;
                self.auto_paused = false;
                self.last_tick_ms = now;
            }
        }
        if self.in_lobby() {
            self.migrate_host();
        }
        self.dirty = true;
    }

    pub fn leave(&mut self, pid: u32, now: i64) {
        let Some(p) = self.player(pid).cloned() else { return };
        if self.in_lobby() {
            self.players.retain(|q| q.id != pid);
            self.sys_chat(format!("{} left the room.", p.name), "party");
            self.migrate_host();
        } else {
            self.disconnect(pid, now);
            self.sys_chat(format!("{} left the game — their seat is kept.", p.name), "public");
        }
        self.dirty = true;
    }

    pub fn kick(&mut self, pid: u32) {
        let Some(p) = self.player(pid).cloned() else { return };
        self.players.retain(|q| q.id != pid);
        self.sys_chat(format!("{} was removed from the room.", p.name), "party");
        self.migrate_host();
        self.dirty = true;
    }

    // ------------------------------------------------------------- start
    pub fn start_errors(&self, override_ready: bool) -> Vec<String> {
        let mut errs: Vec<String> = Vec::new();
        if self.game.is_some() {
            errs.push("A game is already running.".into());
            return errs;
        }
        let eff: Vec<&Player> = self.players.iter().filter(|p| p.is_bot || p.connected).collect();
        let n = eff.len();
        match self.mode.as_str() {
            "mafia" => {
                let setup = mafia_setup(&self.cfg, n);
                errs.extend(setup.errors);
            }
            "draw" => {
                if n < MIN_DRAW_PLAYERS {
                    errs.push(format!("Draw & Guess needs at least {} players (currently {}).", MIN_DRAW_PLAYERS, n));
                }
            }
            "phone" => {
                if n < 2 {
                    errs.push(format!("Telephone needs at least 2 players (currently {}).", n));
                }
            }
            _ => errs.push("Pick a game first: Mafia, Draw & Guess or Telephone.".into()),
        }
        if !override_ready {
            let not_ready: Vec<String> = eff.iter().filter(|p| !p.is_bot && !p.ready).map(|p| p.name.clone()).collect();
            if !not_ready.is_empty() {
                errs.push(format!("Not everyone is ready yet: {}. Ask them to ready up, or start anyway.", not_ready.join(", ")));
            }
        }
        errs
    }

    pub fn start_game(&mut self, override_ready: bool, now: i64) -> Result<(), String> {
        let errs = self.start_errors(override_ready);
        if !errs.is_empty() {
            return Err(errs.join(" "));
        }
        let dropped: Vec<String> = self.players.iter().filter(|p| !p.is_bot && !p.connected).map(|p| p.name.clone()).collect();
        if !dropped.is_empty() {
            self.players.retain(|p| p.is_bot || p.connected);
            for n in dropped {
                self.sys_chat(format!("{} was disconnected and missed the start.", n), "party");
            }
        }
        let ids: Vec<u32> = self.players.iter().map(|p| p.id).collect();
        let names = self.names_map();
        self.paused = None;
        self.auto_paused = false;
        self.bot_plan.clear();
        self.bot_phase_key.clear();
        self.sync_seq = u32::MAX;
        self.last_tick_ms = now;
        match self.mode.as_str() {
            "mafia" => {
                let g = MafiaGame::start(&ids, &names, &self.cfg, &mut self.rng);
                let ms = self.scale_ms(self.cfg.night_secs as i64 * 1000);
                self.phase_ms = ms;
                self.remaining_ms = ms;
                self.sync_seq = g.phase_seq;
                self.game = Some(Game::Mafia(MafiaRt { g }));
            }
            "draw" => {
                let g = DrawGame::new(&self.cfg, &ids, &mut self.rng);
                self.phase_ms = g.phase_ms.max(1);
                self.remaining_ms = self.scale_ms(self.phase_ms);
                self.sync_seq = g.phase_seq;
                self.game = Some(Game::Draw(DrawRt { g }));
            }
            "phone" => {
                let g = PhoneGame::new(&self.cfg, &ids, &mut self.rng);
                self.phase_ms = g.step_ms.max(1);
                self.remaining_ms = self.scale_ms(self.phase_ms);
                self.sync_seq = g.phase_seq;
                self.game = Some(Game::Phone(PhoneRt { g }));
            }
            _ => return Err("Unknown game mode.".into()),
        }
        let label = Self::mode_label(&self.mode);
        self.sys_chat(format!("Game started: {}!", label), "party");
        tick_bots(self, now);
        self.dirty = true;
        Ok(())
    }

    // ------------------------------------------------------------- messages
    pub fn handle_msg(&mut self, pid: u32, msg: C2S, now: i64) -> Result<(), String> {
        self.sync_clock(now);
        let Some(me) = self.player(pid).cloned() else {
            return Err("You are not in this room.".into());
        };
        let is_host = self.host == pid;
        let active = me.connected && !me.inactive;
        let lobby = self.in_lobby();
        match msg {
            C2S::Hello { .. } | C2S::Ping | C2S::Leave | C2S::Kick { .. } => Ok(()),
            C2S::Chat { text } => self.handle_chat(&me, pid, &text),
            C2S::SideChat { channel, text } => self.handle_side_chat(&me, pid, &channel, &text),
            C2S::Ready => {
                if !lobby {
                    return Err("You can only change readiness in the lobby.".into());
                }
                if let Some(pm) = self.player_mut(pid) {
                    pm.ready = !pm.ready;
                }
                self.dirty = true;
                Ok(())
            }
            C2S::SetMode { mode } => {
                if !is_host {
                    return Err("Only the host can choose the game mode.".into());
                }
                if !lobby {
                    return Err("The mode is locked while a game is running.".into());
                }
                if !matches!(mode.as_str(), "mafia" | "draw" | "phone") {
                    return Err("Unknown game mode.".into());
                }
                if self.mode != mode {
                    self.mode = mode.clone();
                    let label = Self::mode_label(&mode);
                    self.sys_chat(format!("Host selected {} for the next round.", label), "party");
                }
                self.dirty = true;
                Ok(())
            }
            C2S::Config { mut cfg } => {
                if !is_host {
                    return Err("Only the host can change the settings.".into());
                }
                if !lobby {
                    return Err("Settings are locked while a game is running.".into());
                }
                cfg.clamp();
                self.cfg = cfg;
                self.dirty = true;
                Ok(())
            }
            C2S::AddBot => {
                if !is_host {
                    return Err("Only the host can add bots.".into());
                }
                if !lobby {
                    return Err("Bots can only be added in the lobby.".into());
                }
                if self.players.len() >= MAX_PLAYERS {
                    return Err(format!("The room is full ({} players max).", MAX_PLAYERS));
                }
                let taken: Vec<String> = self.players.iter().map(|p| p.name.clone()).collect();
                let name = random_bot_name(&taken, &mut self.rng);
                if self.players.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
                    return Err("Every bot name is in use — remove one first.".into());
                }
                let id = self.next_id;
                self.next_id += 1;
                let avatar = Avatar {
                    color: self.rng.below(AVATAR_COLORS.len()) as u8,
                    body: self.rng.below(AVATAR_BODIES.len()) as u8,
                    hat: self.rng.below(AVATAR_HATS.len()) as u8,
                };
                self.players.push(Player {
                    id,
                    name: name.clone(),
                    avatar,
                    ready: true,
                    is_bot: true,
                    token: String::new(),
                    conn_id: None,
                    connected: true,
                    inactive: false,
                    disconnect_at: None,
                });
                self.sys_chat(format!("Bot {} joined the party.", name), "party");
                self.dirty = true;
                Ok(())
            }
            C2S::RemoveBot { id } => {
                if !is_host {
                    return Err("Only the host can remove bots.".into());
                }
                if !lobby {
                    return Err("Bots can only be removed in the lobby.".into());
                }
                let Some(p) = self.player(id).cloned() else {
                    return Err("That player is not in the room.".into());
                };
                if !p.is_bot {
                    return Err("Use Kick to remove a human player.".into());
                }
                self.players.retain(|q| q.id != id);
                self.sys_chat(format!("Bot {} was removed.", p.name), "party");
                self.dirty = true;
                Ok(())
            }
            C2S::Start { override_ready } => {
                if !is_host {
                    return Err("Only the host can start the game.".into());
                }
                if !lobby {
                    return Err("A game is already running.".into());
                }
                self.start_game(override_ready, now)
            }
            C2S::Pause { paused } => {
                if !is_host {
                    return Err("Only the host can pause or resume the game.".into());
                }
                if self.game.is_none() {
                    return Err("There is no game to pause.".into());
                }
                if self.game_finished() {
                    return Err("The game is already over.".into());
                }
                if paused {
                    self.paused = Some("Paused by the host".into());
                } else {
                    self.paused = None;
                }
                self.auto_paused = false;
                self.last_tick_ms = now;
                self.dirty = true;
                Ok(())
            }
            C2S::PlayAgain => {
                if !is_host {
                    return Err("Only the host can start another round.".into());
                }
                if lobby {
                    return Err("There is no finished game.".into());
                }
                if !self.game_finished() {
                    return Err("Finish the current game first.".into());
                }
                self.game = None;
                self.paused = None;
                self.auto_paused = false;
                self.remaining_ms = 0;
                self.phase_ms = 1;
                self.bot_plan.clear();
                self.bot_phase_key.clear();
                self.players.retain(|p| p.is_bot || p.connected);
                for p in self.players.iter_mut() {
                    p.ready = p.is_bot;
                }
                self.sys_chat("Back to the lobby — ready up for another round!", "party");
                self.dirty = true;
                Ok(())
            }
            C2S::SkipDiscussion => {
                if !is_host {
                    return Err("Only the host can skip the discussion.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                let ok = matches!(&self.game, Some(Game::Mafia(g)) if g.phase == Phase::Discussion && !g.finished);
                if !ok {
                    return Err("There is no discussion to skip.".into());
                }
                if let Some(Game::Mafia(g)) = self.game.as_mut() {
                    g.begin_voting();
                    self.sync_seq = g.phase_seq;
                }
                let ms = self.scale_ms(self.cfg.voting_secs as i64 * 1000);
                self.phase_ms = ms;
                self.remaining_ms = ms;
                self.last_tick_ms = now;
                self.bot_plan.clear();
                self.bot_phase_key.clear();
                tick_bots(self, now);
                self.dirty = true;
                Ok(())
            }
            C2S::NightAction { target, value } => {
                if !active {
                    return Err("You are inactive — actions are disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                match &mut self.game {
                    Some(Game::Mafia(g)) => {
                        g.submit_night_action(pid, target, value.as_deref())?;
                        self.dirty = true;
                        Ok(())
                    }
                    _ => Err("Night actions are not available right now.".into()),
                }
            }
            C2S::MafiaVote { target } => {
                if !active {
                    return Err("You are inactive — actions are disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                match &mut self.game {
                    Some(Game::Mafia(g)) => {
                        g.submit_mafia_vote(pid, target)?;
                        self.dirty = true;
                        Ok(())
                    }
                    _ => Err("Mafia votes are not available right now.".into()),
                }
            }
            C2S::DayVote { target } => {
                if !active {
                    return Err("You are inactive — voting is disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                match &mut self.game {
                    Some(Game::Mafia(g)) => {
                        g.submit_day_vote(pid, target)?;
                        self.dirty = true;
                        Ok(())
                    }
                    _ => Err("Voting is not open right now.".into()),
                }
            }
            C2S::ChooseWord { index } => {
                if !active {
                    return Err("You are inactive — actions are disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                let names = self.names_map();
                let res = match &mut self.game {
                    Some(Game::Draw(g)) => g.choose(pid, index, &mut self.rng, &names),
                    _ => Err("It is not time to choose a word.".into()),
                };
                res?;
                self.sync_draw_timers();
                tick_bots(self, now);
                self.dirty = true;
                Ok(())
            }
            C2S::Stroke { stroke } => {
                if !active {
                    return Err("You are inactive — actions are disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                match &mut self.game {
                    Some(Game::Draw(g)) => g.add_stroke(pid, stroke)?,
                    Some(Game::Phone(g)) => g.add_stroke(pid, stroke)?,
                    _ => return Err("There is no canvas open right now.".into()),
                }
                self.dirty = true;
                Ok(())
            }
            C2S::UndoStroke => {
                if !active {
                    return Err("You are inactive — actions are disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                match &mut self.game {
                    Some(Game::Draw(g)) => g.undo(pid)?,
                    Some(Game::Phone(g)) => g.undo_stroke(pid)?,
                    _ => return Err("There is nothing to undo right now.".into()),
                }
                self.dirty = true;
                Ok(())
            }
            C2S::ClearCanvas => {
                if !active {
                    return Err("You are inactive — actions are disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                match &mut self.game {
                    Some(Game::Draw(g)) => g.clear(pid)?,
                    Some(Game::Phone(g)) => g.clear_strokes(pid)?,
                    _ => return Err("There is nothing to clear right now.".into()),
                }
                self.dirty = true;
                Ok(())
            }
            C2S::PhoneText { text } => {
                if !active {
                    return Err("You are inactive — actions are disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                let names = self.names_map();
                let mut advance = false;
                match &mut self.game {
                    Some(Game::Phone(g)) => {
                        g.submit_text(pid, &text, &names)?;
                        if g.phase == PhonePhase::Step && g.all_submitted() {
                            advance = true;
                        }
                    }
                    _ => return Err("Text submissions are not available right now.".into()),
                }
                if advance {
                    self.phone_advance_step();
                    tick_bots(self, now);
                } else {
                    self.dirty = true;
                }
                Ok(())
            }
            C2S::PhoneDone => {
                if !active {
                    return Err("You are inactive — actions are disabled.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                let mut advance = false;
                match &mut self.game {
                    Some(Game::Phone(g)) => {
                        g.submit_drawing(pid)?;
                        if g.phase == PhonePhase::Step && g.all_submitted() {
                            advance = true;
                        }
                    }
                    _ => return Err("There is nothing to finish right now.".into()),
                }
                if advance {
                    self.phone_advance_step();
                    tick_bots(self, now);
                } else {
                    self.dirty = true;
                }
                Ok(())
            }
            C2S::RevealStep { delta } => {
                if !is_host {
                    return Err("Only the host moves through the reveal.".into());
                }
                match &mut self.game {
                    Some(Game::Phone(g)) => g.reveal_step(delta)?,
                    _ => return Err("There is nothing to reveal right now.".into()),
                }
                self.dirty = true;
                Ok(())
            }
            C2S::RevealFinish => {
                if !is_host {
                    return Err("Only the host can finish the reveal.".into());
                }
                match &mut self.game {
                    Some(Game::Phone(g)) => g.reveal_finish()?,
                    _ => return Err("There is nothing to reveal right now.".into()),
                }
                self.on_game_over();
                Ok(())
            }
        }
    }

    fn handle_chat(&mut self, me: &Player, pid: u32, raw: &str) -> Result<(), String> {
        let text: String = raw.trim().chars().filter(|c| !c.is_control()).take(240).collect();
        let text = text.trim().to_string();
        if text.is_empty() {
            return Ok(());
        }
        let names = self.names_map();
        let mut sync_draw = false;
        match &mut self.game {
            None => {
                self.chat.push(ChatMsg::chat(pid, me.name.clone(), text, "party"));
                trim_chat(&mut self.chat);
            }
            Some(Game::Mafia(g)) => {
                if g.finished {
                    return Err("The game is over.".into());
                }
                let Some(mp) = g.player(pid).cloned() else {
                    return Err("You are not part of this game.".into());
                };
                if !mp.alive {
                    return Err("Dead players cannot chat publicly.".into());
                }
                if !matches!(g.phase, Phase::Discussion | Phase::Voting) {
                    return Err("Public chat is open during the Day only.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                if !(me.connected && !me.inactive) {
                    return Err("You are disconnected or inactive.".into());
                }
                g.chat.push(ChatMsg::chat(pid, me.name.clone(), text, "public"));
                trim_chat(&mut g.chat);
            }
            Some(Game::Draw(g)) => {
                if g.phase == DrawPhase::Ended {
                    return Err("The game is over.".into());
                }
                if self.paused.is_some() {
                    return Err("The game is paused.".into());
                }
                if !(me.connected && !me.inactive) {
                    return Err("You are not active in this game.".into());
                }
                let mut accepted = false;
                if g.phase == DrawPhase::Drawing && g.drawer != pid && !g.guessed.contains(&pid) && !g.word.is_empty() && normalize_guess(&text) == normalize_guess(&g.word) {
                    let total = if self.phase_ms > 0 { self.phase_ms } else { 1 };
                    let frac = ((self.remaining_ms.max(0) as f32) / (total as f32)).clamp(0.0, 1.0);
                    g.accept_guess_at(pid, &me.name, &names, frac);
                    accepted = true;
                }
                if !accepted {
                    g.handle_chat(pid, &me.name, &text, &names, &mut self.rng);
                } else {
                    sync_draw = true;
                }
            }
            Some(Game::Phone(_)) => {
                return Err("Telephone uses the submission box, not chat.".into());
            }
        }
        if sync_draw {
            self.sync_draw_timers();
        }
        self.dirty = true;
        Ok(())
    }

    fn handle_side_chat(&mut self, me: &Player, pid: u32, channel: &str, raw: &str) -> Result<(), String> {
        let text: String = raw.trim().chars().filter(|c| !c.is_control()).take(240).collect();
        let text = text.trim().to_string();
        if text.is_empty() {
            return Ok(());
        }
        let Some(Game::Mafia(g)) = self.game.as_mut() else {
            return Err("That channel is not available right now.".into());
        };
        if g.finished {
            return Err("The game is over.".into());
        }
        let Some(mp) = g.player(pid).cloned() else {
            return Err("You are not part of this game.".into());
        };
        if !(me.connected && !me.inactive) {
            return Err("You are disconnected or inactive.".into());
        }
        match channel {
            "dead" => {
                if mp.alive {
                    return Err("Only dead players can use dead chat.".into());
                }
                if !self.cfg.dead_chat {
                    return Err("Dead chat is disabled in this room.".into());
                }
                g.dead_chat.push(ChatMsg::chat(pid, me.name.clone(), text, "dead"));
                trim_chat(&mut g.dead_chat);
            }
            "seance" => {
                if !self.cfg.medium_enabled {
                    return Err("The séance is disabled in this room.".into());
                }
                if g.phase != Phase::Night {
                    return Err("The séance is only open at Night.".into());
                }
                let allowed = (mp.alive && mp.role == Role::Medium) || (!mp.alive && mp.role.team() == Team::Town);
                if !allowed {
                    return Err("Only the Medium and dead Town can use the séance.".into());
                }
                g.seance_chat.push(ChatMsg::chat(pid, me.name.clone(), text, "seance"));
                trim_chat(&mut g.seance_chat);
            }
            "mafia" => {
                if g.phase != Phase::Night {
                    return Err("Mafia chat is only open at Night.".into());
                }
                if !(mp.alive && mp.role.is_mafia()) {
                    return Err("Only living Mafia can use Mafia chat.".into());
                }
                g.mafia_chat.push(ChatMsg::chat(pid, me.name.clone(), text, "mafia"));
                trim_chat(&mut g.mafia_chat);
            }
            _ => return Err("Unknown chat channel.".into()),
        }
        self.dirty = true;
        Ok(())
    }

    // ------------------------------------------------------------- timers
    pub fn sync_draw_timers(&mut self) {
        if let Some(Game::Draw(g)) = &self.game {
            if g.phase_seq != self.sync_seq {
                self.sync_seq = g.phase_seq;
                if g.phase == DrawPhase::Ended || g.phase_ms <= 0 {
                    self.phase_ms = 0;
                    self.remaining_ms = IDLE_MS;
                } else {
                    self.phase_ms = g.phase_ms;
                    self.remaining_ms = self.scale_ms(g.phase_ms);
                }
                self.dirty = true;
            }
        }
    }

    pub fn sync_phone_timers(&mut self) {
        if let Some(Game::Phone(g)) = &self.game {
            if g.phase_seq != self.sync_seq {
                self.sync_seq = g.phase_seq;
                if g.phase == PhonePhase::Step {
                    self.phase_ms = g.step_ms.max(1);
                    self.remaining_ms = self.scale_ms(self.phase_ms);
                } else {
                    self.phase_ms = 0;
                    self.remaining_ms = IDLE_MS;
                }
                self.dirty = true;
            }
        }
    }

    pub fn phone_advance_step(&mut self) {
        if !matches!(&self.game, Some(Game::Phone(g)) if g.phase == PhonePhase::Step) {
            return;
        }
        let names = self.names_map();
        let bot_ids: Vec<u32> = self.players.iter().filter(|p| p.is_bot).map(|p| p.id).collect();
        if let Some(Game::Phone(g)) = self.game.as_mut() {
            if g.phase == PhonePhase::Step {
                g.finish_step(&mut self.rng, &names, &|id| bot_ids.contains(&id));
            }
        }
        self.sync_phone_timers();
        self.dirty = true;
    }

    fn phone_in_step(&self) -> bool {
        matches!(&self.game, Some(Game::Phone(g)) if g.phase == PhonePhase::Step)
    }

    fn on_game_over(&mut self) {
        let over = self.game_finished();
        if over {
            self.paused = None;
            self.auto_paused = false;
            self.phase_ms = 0;
            self.remaining_ms = IDLE_MS;
        }
        self.dirty = true;
    }

    fn set_mafia_timer(&mut self, ms: i64) {
        let ms = self.scale_ms(ms);
        self.phase_ms = ms;
        self.remaining_ms = ms;
    }

    fn advance_mafia(&mut self) {
        let names = self.names_map();
        let mut next: u8 = 0;
        if let Some(Game::Mafia(g)) = self.game.as_mut() {
            match g.phase {
                Phase::Night => {
                    g.resolve_night(&self.cfg, &mut self.rng, &names);
                    g.announce_morning();
                    if g.check_win().is_none() {
                        g.begin_discussion(&names);
                        next = 2;
                    }
                }
                Phase::Discussion => {
                    g.begin_voting();
                    next = 3;
                }
                Phase::Voting => {
                    g.end_voting(&self.cfg, &names);
                    if g.check_win().is_none() {
                        g.begin_night();
                        next = 1;
                    }
                }
                Phase::Ended => {}
            }
        }
        match next {
            1 => self.set_mafia_timer(self.cfg.night_secs as i64 * 1000),
            2 => self.set_mafia_timer(self.cfg.discussion_secs as i64 * 1000),
            3 => self.set_mafia_timer(self.cfg.voting_secs as i64 * 1000),
            _ => {
                self.on_game_over();
                return;
            }
        }
        if let Some(Game::Mafia(g)) = &self.game {
            self.sync_seq = g.phase_seq;
        }
        self.bot_plan.clear();
        self.bot_phase_key.clear();
        if next == 2 || next == 3 {
            if let Some(Game::Mafia(g)) = self.game.as_mut() {
                g.chat.push(ChatMsg::system(
                    if next == 2 {
                        "Discussion has begun. Talk, accuse, defend!"
                    } else {
                        "Voting has begun. Cast your vote or Skip."
                    },
                    "public",
                ));
            }
        }
        self.dirty = true;
    }

    fn advance_draw(&mut self) {
        let names = self.names_map();
        let mut ended_now = false;
        if let Some(Game::Draw(g)) = self.game.as_mut() {
            match g.phase {
                DrawPhase::Choosing => g.auto_choose(&mut self.rng, &names),
                DrawPhase::Drawing => g.finish_drawing(&names, false),
                DrawPhase::RoundEnd => ended_now = g.next_turn(&mut self.rng, &names),
                DrawPhase::Ended => {}
            }
        }
        self.sync_draw_timers();
        if ended_now {
            self.on_game_over();
        }
        self.dirty = true;
    }

    fn advance_phone(&mut self) {
        if self.phone_in_step() {
            self.phone_advance_step();
        }
    }

    // ------------------------------------------------------------- tick & alarm
    pub fn tick(&mut self, now: i64) {
        let dt = (now - self.last_tick_ms).max(0);
        self.last_tick_ms = now;

        let dc_ms = self.scale_ms(self.cfg.disconnect_secs as i64 * 1000);
        let lobby = self.in_lobby();
        let mut removed: Vec<(u32, String)> = Vec::new();
        let mut inactivated: Vec<(u32, String)> = Vec::new();
        for p in self.players.iter_mut() {
            if p.is_bot || p.connected {
                continue;
            }
            if let Some(t) = p.disconnect_at {
                if now - t >= dc_ms {
                    p.disconnect_at = None;
                    if lobby {
                        removed.push((p.id, p.name.clone()));
                    } else if !p.inactive {
                        p.inactive = true;
                        inactivated.push((p.id, p.name.clone()));
                    }
                }
            }
        }
        let any_removed = !removed.is_empty();
        let any_inactive = !inactivated.is_empty();
        for (id, name) in removed {
            self.players.retain(|p| p.id != id);
            self.sys_chat(format!("{} timed out and was removed.", name), "party");
        }
        for (_, name) in &inactivated {
            self.sys_chat(format!("{} timed out and is now inactive — missed actions count as no action.", name), "public");
        }
        if any_inactive {
            self.dirty = true;
        }
        if any_removed {
            self.migrate_host();
        }
        if lobby {
            return;
        }
        self.migrate_host();
        if self.game_finished() || self.paused.is_some() {
            return;
        }

        let prev_seq = self.sync_seq;
        tick_bots(self, now);
        self.sync_draw_timers();
        self.sync_phone_timers();
        if self.sync_seq != prev_seq {
            self.dirty = true;
        }
        if self.game_finished() || self.paused.is_some() {
            return;
        }
        if !self.has_active_timer() {
            return;
        }
        self.remaining_ms -= dt;
        if self.remaining_ms > 0 {
            return;
        }
        match self.game_mode() {
            Some("mafia") => self.advance_mafia(),
            Some("draw") => self.advance_draw(),
            Some("phone") => self.advance_phone(),
            _ => {}
        }
        if !self.game_finished() && self.paused.is_none() {
            tick_bots(self, now);
            self.sync_draw_timers();
            self.sync_phone_timers();
        }
    }

    pub fn next_alarm_ms(&self) -> Option<i64> {
        let mut best: Option<i64> = None;
        let mut consider = |t: i64| {
            best = Some(match best {
                Some(cur) => cur.min(t),
                None => t,
            });
        };

        let dc_ms = self.scale_ms(self.cfg.disconnect_secs as i64 * 1000);
        for p in &self.players {
            if !p.is_bot && !p.connected {
                if let Some(t) = p.disconnect_at {
                    consider(t + dc_ms);
                }
            }
        }

        if self.has_active_timer() {
            consider(self.last_tick_ms + self.remaining_ms.max(0));
            match &self.game {
                Some(Game::Mafia(g)) => {
                    for p in &self.players {
                        if !p.is_bot {
                            continue;
                        }
                        if !g.player(p.id).map(|mp| mp.alive).unwrap_or(false) {
                            continue;
                        }
                        if let Some(pl) = self.bot_plan.get(&p.id) {
                            match g.phase {
                                Phase::Night | Phase::Voting if !pl.done => consider(pl.next_at),
                                Phase::Discussion if pl.stage < 3 => consider(pl.next_at),
                                _ => {}
                            }
                        }
                    }
                }
                Some(Game::Draw(g)) => {
                    for p in &self.players {
                        if !p.is_bot {
                            continue;
                        }
                        let Some(pl) = self.bot_plan.get(&p.id) else { continue };
                        match g.phase {
                            DrawPhase::Choosing if p.id == g.drawer && !pl.done && pl.next_at > 0 => {
                                consider(pl.next_at);
                            }
                            DrawPhase::Drawing => {
                                if p.id == g.drawer && !pl.strokes.is_empty() && pl.next_stroke_at > 0 {
                                    consider(pl.next_stroke_at);
                                } else if p.id != g.drawer && !g.guessed.contains(&p.id) {
                                    if !pl.wrong_done && pl.wrong_at > 0 && pl.wrong_at < i64::MAX {
                                        consider(pl.wrong_at);
                                    }
                                    if pl.guess_at > 0 && pl.guess_at < i64::MAX {
                                        consider(pl.guess_at);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Some(Game::Phone(g)) if g.phase == PhonePhase::Step => {
                    for p in &self.players {
                        if !p.is_bot || g.submitted.contains(&p.id) {
                            continue;
                        }
                        if let Some(pl) = self.bot_plan.get(&p.id) {
                            if pl.next_at > 0 {
                                consider(pl.next_at);
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        best
    }

    // ------------------------------------------------------------- snapshot
    pub fn snapshot_for(&self, viewer: u32, now: i64) -> Snapshot {
        let mut snap = Snapshot::default();
        snap.code = self.code.clone();
        snap.invite_code = self.code.clone();
        snap.you = viewer;
        snap.host = self.host;
        snap.players = self
            .players
            .iter()
            .map(|p| PlayerView {
                id: p.id,
                name: p.name.clone(),
                avatar: p.avatar,
                ready: p.ready,
                connected: p.connected,
                is_host: p.id == self.host,
                is_bot: p.is_bot,
                inactive: p.inactive,
            })
            .collect();
        snap.mode = self.mode.clone();
        snap.in_game = self.game_mode().map(|s| s.to_string());
        snap.chat = self.chat.iter().rev().take(80).rev().cloned().collect();
        snap.cfg = self.cfg.clone();
        snap.paused = self.paused.clone();
        snap.ready_count = self.players.iter().filter(|p| p.ready).count() as u32;
        snap.player_count = self.players.len() as u32;
        snap.mafia_setup = mafia_setup(&self.cfg, self.players.iter().filter(|p| p.is_bot || p.connected).count());
        snap.server_time_ms = now.max(0) as u64;
        snap.phase_ends_at_ms = if self.has_active_timer() {
            Some(now + self.remaining_ms.max(0))
        } else {
            None
        };
        snap.draw_min_players = MIN_DRAW_PLAYERS as u32;
        let names = self.names_map();
        let online = self.online_ids();
        let offline = self.offline_ids();
        match &self.game {
            Some(Game::Mafia(g)) => {
                let can_act = online.contains(&viewer) && self.paused.is_none();
                let mut mv = g.view_for(
                    viewer,
                    &self.cfg,
                    self.remaining_ms.max(0),
                    self.phase_ms.max(1),
                    can_act,
                    self.host == viewer,
                    self.paused.as_deref(),
                    self.host,
                    &names,
                    &offline,
                );
                for pv in mv.players.iter_mut() {
                    if let Some(p) = self.player(pv.id) {
                        pv.disconnected = !p.connected && pv.alive;
                        pv.inactive = p.inactive;
                    }
                }
                snap.phase_seq = g.phase_seq;
                snap.mafia = Some(mv);
            }
            Some(Game::Draw(g)) => {
                let mut dv = g.make_view(viewer, &self.cfg, &online, self.remaining_ms.max(0), self.paused.clone(), self.host);
                dv.phase_ms = self.phase_ms.max(1);
                snap.phase_seq = g.phase_seq;
                snap.draw = Some(dv);
            }
            Some(Game::Phone(g)) => {
                let mut pv = g.make_view(viewer, self.remaining_ms.max(0), self.paused.clone(), &online);
                pv.step_ms = self.phase_ms.max(1);
                snap.phase_seq = g.phase_seq.wrapping_mul(16).wrapping_add((g.reveal_index as u32) % 16);
                snap.phone = Some(pv);
            }
            None => {}
        }
        snap
    }
}

pub fn trim_chat(v: &mut Vec<ChatMsg>) {
    if v.len() > 140 {
        let extra = v.len() - 140;
        v.drain(0..extra);
    }
}

pub fn sanitize_name(raw: &str) -> String {
    let s: String = raw.trim().chars().filter(|c| !c.is_control()).take(16).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        "Player".into()
    } else {
        s
    }
}
