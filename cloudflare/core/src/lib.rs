pub mod bots;
pub mod content;
pub mod draw;
pub mod mafia;
pub mod model;
pub mod phone;
pub mod room;

use content::{random_token, Rng};
use model::{Avatar, C2S, MAX_PLAYERS, S2C, AVATAR_BODIES, AVATAR_COLORS, AVATAR_HATS};
use room::{sanitize_name, Player, Room};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutboundMsg {
    pub conn_id: u32,
    pub json: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EngineOutput {
    pub messages: Vec<OutboundMsg>,
    pub next_alarm_ms: Option<f64>,
    pub should_delete: bool,
    pub persist: bool,
}

#[wasm_bindgen]
#[derive(Clone, Serialize, Deserialize)]
pub struct RoomEngine {
    room: Room,
}

#[wasm_bindgen]
impl RoomEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(code: &str, now_ms: f64) -> RoomEngine {
        let now = now_ms as i64;
        let norm_code = code.trim().to_uppercase();
        let mut seed = now as u64;
        for b in norm_code.as_bytes() {
            seed = seed.wrapping_mul(31).wrapping_add(*b as u64);
        }
        RoomEngine {
            room: Room::new(norm_code, 1.0, Rng::new(seed), now),
        }
    }

    pub fn handle_c2s(&mut self, conn_id: u32, json: &str, now_ms: f64) -> String {
        let now = now_ms as i64;
        let mut out: Vec<OutboundMsg> = Vec::new();
        let msg: C2S = match serde_json::from_str(json) {
            Ok(m) => m,
            Err(e) => {
                Self::push_msg(&mut out, conn_id, &S2C::Error { msg: format!("Invalid message: {}", e) });
                return self.finish_output(out, false, false);
            }
        };

        match msg {
            C2S::Ping => {
                Self::push_msg(&mut out, conn_id, &S2C::Pong);
                return self.finish_output(out, false, false);
            }
            C2S::Hello { name, avatar, code, create, resume } => {
                self.handle_hello(conn_id, name, avatar, code, create, resume, now, &mut out);
            }
            C2S::Leave => {
                if let Some(pid) = self.room.player_by_conn(conn_id as u64).map(|p| p.id) {
                    self.room.leave(pid, now);
                }
            }
            C2S::Kick { id } => {
                self.handle_kick(conn_id, id, &mut out);
            }
            other => {
                let Some(pid) = self.room.player_by_conn(conn_id as u64).map(|p| p.id) else {
                    Self::push_msg(&mut out, conn_id, &S2C::Error { msg: "Join or create a room first.".into() });
                    return self.finish_output(out, false, false);
                };
                if let Err(e) = self.room.handle_msg(pid, other, now) {
                    Self::push_msg(&mut out, conn_id, &S2C::Error { msg: e });
                }
            }
        }

        let mutated = self.room.dirty;
        if self.room.dirty {
            self.broadcast_snapshots(now, &mut out);
            self.room.dirty = false;
        }
        self.finish_output(out, mutated, true)
    }

    pub fn on_disconnect(&mut self, conn_id: u32, now_ms: f64) -> String {
        let now = now_ms as i64;
        let mut out: Vec<OutboundMsg> = Vec::new();
        if let Some(pid) = self.room.player_by_conn(conn_id as u64).map(|p| p.id) {
            self.room.disconnect(pid, now);
        }
        let mutated = self.room.dirty;
        if self.room.dirty {
            self.broadcast_snapshots(now, &mut out);
            self.room.dirty = false;
        }
        self.finish_output(out, mutated, true)
    }

    pub fn tick(&mut self, now_ms: f64) -> String {
        let now = now_ms as i64;
        let mut out: Vec<OutboundMsg> = Vec::new();
        self.room.tick(now);
        let mutated = self.room.dirty;
        if self.room.dirty {
            self.broadcast_snapshots(now, &mut out);
            self.room.dirty = false;
        }
        self.finish_output(out, mutated, true)
    }

    pub fn next_alarm_ms(&self) -> Option<f64> {
        self.room.next_alarm_ms().map(|t| t as f64)
    }

    pub fn snapshot_for(&self, player_id: u32, now_ms: f64) -> String {
        let snap = self.room.snapshot_for(player_id, now_ms as i64);
        serde_json::to_string(&S2C::Snapshot { snap: Box::new(snap) }).unwrap_or_default()
    }

    pub fn export_state(&self) -> String {
        serde_json::to_string(&self.room).unwrap_or_default()
    }

    pub fn import_state(json: &str) -> Result<RoomEngine, JsValue> {
        let room: Room = serde_json::from_str(json)
            .map_err(|e| JsValue::from_str(&format!("Failed to import RoomEngine state: {}", e)))?;
        Ok(RoomEngine { room })
    }
}

impl RoomEngine {
    fn push_msg(out: &mut Vec<OutboundMsg>, conn_id: u32, msg: &S2C) {
        if let Ok(json) = serde_json::to_string(msg) {
            out.push(OutboundMsg { conn_id, json });
        }
    }

    fn finish_output(&self, messages: Vec<OutboundMsg>, persist: bool, allow_delete: bool) -> String {
        let out = EngineOutput {
            messages,
            next_alarm_ms: self.next_alarm_ms(),
            should_delete: allow_delete && self.room.should_be_deleted(),
            persist,
        };
        serde_json::to_string(&out).unwrap_or_else(|_| r#"{"messages":[],"next_alarm_ms":null,"should_delete":false,"persist":false}"#.into())
    }

    fn broadcast_snapshots(&self, now: i64, out: &mut Vec<OutboundMsg>) {
        for p in &self.room.players {
            if p.is_bot || !p.connected {
                continue;
            }
            let Some(cid) = p.conn_id else { continue };
            let snap = self.room.snapshot_for(p.id, now);
            Self::push_msg(out, cid as u32, &S2C::Snapshot { snap: Box::new(snap) });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_hello(
        &mut self,
        conn_id: u32,
        name: String,
        avatar: Avatar,
        code: Option<String>,
        create: bool,
        resume: Option<String>,
        now: i64,
        out: &mut Vec<OutboundMsg>,
    ) {
        if self.room.player_by_conn(conn_id as u64).is_some() {
            Self::push_msg(out, conn_id, &S2C::Error { msg: "You are already in a room.".into() });
            return;
        }

        // 1) Resume an existing seat by token.
        if let Some(tok) = resume {
            let found = self
                .room
                .players
                .iter()
                .find(|p| !p.is_bot && !p.token.is_empty() && p.token == tok)
                .map(|p| (p.id, p.token.clone(), p.conn_id));
            if let Some((pid, token, old_conn)) = found {
                if let Some(oldc) = old_conn {
                    if oldc != conn_id as u64 {
                        Self::push_msg(
                            out,
                            oldc as u32,
                            &S2C::Error { msg: "Your seat was opened in another window.".into() },
                        );
                    }
                }
                if let Some(pm) = self.room.player_mut(pid) {
                    pm.conn_id = Some(conn_id as u64);
                }
                self.room.on_reconnected(pid, now);
                Self::push_msg(
                    out,
                    conn_id,
                    &S2C::Welcome {
                        you: pid,
                        token,
                        code: self.room.code.clone(),
                        host_addr: String::new(),
                    },
                );
                return;
            }
            Self::push_msg(
                out,
                conn_id,
                &S2C::Error { msg: "Your session expired. Please join the room again.".into() },
            );
            return;
        }

        let name = sanitize_name(&name);
        let avatar = Avatar {
            color: avatar.color % AVATAR_COLORS.len() as u8,
            body: avatar.body % AVATAR_BODIES.len() as u8,
            hat: avatar.hat % AVATAR_HATS.len() as u8,
        };

        if create {
            if !self.room.players.is_empty() {
                Self::push_msg(out, conn_id, &S2C::Error { msg: "This room already exists.".into() });
                return;
            }
            let token = random_token(&mut self.room.rng);
            self.room.host = 0;
            self.room.next_id = 1;
            self.room.players.push(Player {
                id: 0,
                name: name.clone(),
                avatar,
                ready: false,
                is_bot: false,
                token: token.clone(),
                conn_id: Some(conn_id as u64),
                connected: true,
                inactive: false,
                disconnect_at: None,
            });
            self.room.sys_chat(
                format!("{} created the room. Share code {} to invite friends!", name, self.room.code),
                "party",
            );
            Self::push_msg(
                out,
                conn_id,
                &S2C::Welcome {
                    you: 0,
                    token,
                    code: self.room.code.clone(),
                    host_addr: String::new(),
                },
            );
            return;
        }

        if let Some(c) = code {
            let norm = c.trim().to_uppercase();
            if !norm.is_empty() && norm != self.room.code {
                Self::push_msg(
                    out,
                    conn_id,
                    &S2C::Error {
                        msg: format!("No room found with code \"{}\". Check the code and try again.", norm),
                    },
                );
                return;
            }
        }
        if self.room.players.is_empty() {
            Self::push_msg(
                out,
                conn_id,
                &S2C::Error {
                    msg: format!("No room found with code \"{}\". Check the code and try again.", self.room.code),
                },
            );
            return;
        }
        if !self.room.in_lobby() {
            Self::push_msg(
                out,
                conn_id,
                &S2C::Error { msg: "That room is in the middle of a game. Try again when it finishes.".into() },
            );
            return;
        }
        if self.room.players.len() >= MAX_PLAYERS {
            Self::push_msg(
                out,
                conn_id,
                &S2C::Error { msg: format!("That room is full ({} players max).", MAX_PLAYERS) },
            );
            return;
        }
        if self.room.players.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
            Self::push_msg(
                out,
                conn_id,
                &S2C::Error {
                    msg: format!("The name \"{}\" is already taken in that room. Pick another one.", name),
                },
            );
            return;
        }

        let pid = self.room.next_id;
        self.room.next_id += 1;
        let token = random_token(&mut self.room.rng);
        self.room.players.push(Player {
            id: pid,
            name: name.clone(),
            avatar,
            ready: false,
            is_bot: false,
            token: token.clone(),
            conn_id: Some(conn_id as u64),
            connected: true,
            inactive: false,
            disconnect_at: None,
        });
        self.room.sys_chat(format!("{} joined the party.", name), "party");
        Self::push_msg(
            out,
            conn_id,
            &S2C::Welcome {
                you: pid,
                token,
                code: self.room.code.clone(),
                host_addr: String::new(),
            },
        );
    }

    fn handle_kick(&mut self, conn_id: u32, id: u32, out: &mut Vec<OutboundMsg>) {
        let Some(pid) = self.room.player_by_conn(conn_id as u64).map(|p| p.id) else {
            Self::push_msg(out, conn_id, &S2C::Error { msg: "Join or create a room first.".into() });
            return;
        };
        if self.room.host != pid {
            Self::push_msg(out, conn_id, &S2C::Error { msg: "Only the host can remove players.".into() });
            return;
        }
        if !self.room.in_lobby() {
            Self::push_msg(out, conn_id, &S2C::Error { msg: "Players can only be removed in the lobby.".into() });
            return;
        }
        if id == pid {
            Self::push_msg(out, conn_id, &S2C::Error { msg: "Use Leave to exit the room.".into() });
            return;
        }
        let Some(target) = self.room.player(id).cloned() else {
            Self::push_msg(out, conn_id, &S2C::Error { msg: "That player is not in the room.".into() });
            return;
        };
        if target.is_bot {
            Self::push_msg(out, conn_id, &S2C::Error { msg: "Use Remove for bots.".into() });
            return;
        }
        self.room.kick(id);
        if let Some(tc) = target.conn_id {
            Self::push_msg(
                out,
                tc as u32,
                &S2C::Error { msg: "You were removed from the room by the host.".into() },
            );
        }
    }
}
