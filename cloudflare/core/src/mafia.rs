// Server-authoritative Mafia rules engine.
use crate::content::Rng;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Phase {
    Night,
    Discussion,
    Voting,
    Ended,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MafiaPlayer {
    pub id: u32,
    pub role: Role,
    pub alive: bool,
    pub revealed: bool,
    pub shots_left: u8,
    pub janitor_left: u8,
    pub personal_win: Option<String>,
    pub executioner_target: Option<u32>,
    pub night_target: Option<u32>,
    pub mafia_vote: Option<u32>,
    pub ignite: bool,
    pub last_protected: Option<u32>,
    pub notes: Vec<String>,
    pub doused: bool,
    pub mayor_revealed: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct MafiaGame {
    pub phase: Phase,
    pub day: u32,
    pub players: Vec<MafiaPlayer>,
    pub chat: Vec<ChatMsg>,
    pub dead_chat: Vec<ChatMsg>,
    pub seance_chat: Vec<ChatMsg>,
    pub mafia_chat: Vec<ChatMsg>,
    pub votes: HashMap<u32, Option<u32>>,
    pub last_tallies: Vec<(Option<u32>, u32)>,
    pub vote_report: Option<String>,
    pub log: Vec<LogEntry>,
    pub morning_report: Vec<String>,
    pub winner: Option<String>,
    pub winner_label: Option<String>,
    pub personal_wins: Vec<(u32, String)>,
    pub phase_seq: u32,
    pub finished: bool,
    pub cfg: RoomConfig,
    pub mafia_bot_target: Option<u32>,
}

fn nm(names: &HashMap<u32, String>, id: u32) -> String {
    names.get(&id).cloned().unwrap_or_else(|| format!("Player {}", id + 1))
}

impl MafiaGame {
    pub fn start(ids: &[u32], names: &HashMap<u32, String>, cfg: &RoomConfig, rng: &mut Rng) -> MafiaGame {
        let setup = mafia_setup(cfg, ids.len());
        let mut roles: Vec<Role> = Vec::new();
        for _ in 0..setup.mafia {
            roles.push(Role::Mafioso);
        }
        roles.push(Role::Detective);
        roles.push(Role::Doctor);
        for (r, c) in &setup.advanced {
            for _ in 0..*c {
                roles.push(*r);
            }
        }
        while roles.len() < ids.len() {
            roles.push(Role::Villager);
        }
        roles.truncate(ids.len());
        rng.shuffle(&mut roles);

        let mut players: Vec<MafiaPlayer> = Vec::new();
        for (i, id) in ids.iter().enumerate() {
            let role = roles[i];
            players.push(MafiaPlayer {
                id: *id,
                role,
                alive: true,
                revealed: false,
                shots_left: if role == Role::Vigilante { cfg.vigilante_shots } else { 0 },
                janitor_left: if role == Role::Janitor { cfg.janitor_uses } else { 0 },
                personal_win: None,
                executioner_target: None,
                night_target: None,
                mafia_vote: None,
                ignite: false,
                last_protected: None,
                notes: Vec::new(),
                doused: false,
                mayor_revealed: false,
            });
        }
        // Executioner gets a living Town target.
        let town_ids: Vec<u32> = players.iter().filter(|p| p.role.team() == Team::Town).map(|p| p.id).collect();
        for p in players.iter_mut() {
            if p.role == Role::Executioner && !town_ids.is_empty() {
                p.executioner_target = Some(town_ids[rng.below(town_ids.len())]);
            }
        }
        let exec_notes: Vec<(u32, u32)> = players.iter().filter(|p| p.role == Role::Executioner && p.executioner_target.is_some()).map(|p| (p.id, p.executioner_target.unwrap())).collect();
        let mut g = MafiaGame {
            phase: Phase::Night,
            day: 0,
            players,
            chat: Vec::new(),
            dead_chat: Vec::new(),
            seance_chat: Vec::new(),
            mafia_chat: Vec::new(),
            votes: HashMap::new(),
            last_tallies: Vec::new(),
            vote_report: None,
            log: Vec::new(),
            morning_report: Vec::new(),
            winner: None,
            winner_label: None,
            personal_wins: Vec::new(),
            phase_seq: 0,
            finished: false,
            cfg: cfg.clone(),
            mafia_bot_target: None,
        };
        for (eid, t) in exec_notes {
            let line = format!("Your secret target is {}. Get them eliminated by a Day vote to win. If they die any other way, you become a Survivor.", nm(names, t));
            if let Some(p) = g.player_mut(eid) {
                p.notes.push(line);
            }
        }
        g.log.push(LogEntry { day: 1, tag: "system".into(), text: format!("The game begins with {} players. Roles are dealt at random.", g.players.len()) });
        g.begin_night();
        g
    }

    pub fn player(&self, id: u32) -> Option<&MafiaPlayer> {
        self.players.iter().find(|p| p.id == id)
    }
    pub fn player_mut(&mut self, id: u32) -> Option<&mut MafiaPlayer> {
        self.players.iter_mut().find(|p| p.id == id)
    }
    pub fn alive_ids(&self) -> Vec<u32> {
        self.players.iter().filter(|p| p.alive).map(|p| p.id).collect()
    }
    pub fn living_count(&self) -> usize {
        self.players.iter().filter(|p| p.alive).count()
    }
    pub fn any_living_doused(&self) -> bool {
        self.players.iter().any(|p| p.alive && p.doused)
    }

    fn log(&mut self, tag: &str, text: impl Into<String>) {
        let day = self.day;
        self.log.push(LogEntry { day, tag: tag.into(), text: text.into() });
    }

    // ------------------------------------------------------------------ phases
    pub fn begin_night(&mut self) {
        self.day += 1;
        self.phase = Phase::Night;
        self.phase_seq += 1;
        self.chat.clear();
        self.mafia_chat.clear();
        self.seance_chat.clear();
        self.votes.clear();
        self.last_tallies.clear();
        self.vote_report = None;
        self.morning_report.clear();
        self.mafia_bot_target = None;
        for p in self.players.iter_mut() {
            p.night_target = None;
            p.mafia_vote = None;
            p.ignite = false;
        }
        let text = if self.day == 1 { "Night 1 falls. The town sleeps.".to_string() } else { format!("Night {} falls. The town sleeps.", self.day) };
        self.log("night", text);
    }

    /// Resolve the night. Public morning lines land in `morning_report`.
    pub fn resolve_night(&mut self, cfg: &RoomConfig, rng: &mut Rng, names: &HashMap<u32, String>) {
        let day = self.day;
        let snapshot: Vec<MafiaPlayer> = self.players.clone();
        let find = |id: u32| snapshot.iter().find(|p| p.id == id).cloned();
        let alive = |id: u32| find(id).map(|p| p.alive).unwrap_or(false);

        let mut blocked: HashSet<u32> = HashSet::new();
        let mut visits: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut target_visitors: HashMap<u32, Vec<u32>> = HashMap::new();
        fn add_visit(visitor: u32, target: u32, visits: &mut HashMap<u32, Vec<u32>>, tv: &mut HashMap<u32, Vec<u32>>) {
            let list = visits.entry(visitor).or_default();
            if !list.contains(&target) {
                list.push(target);
            }
            let l2 = tv.entry(target).or_default();
            if !l2.contains(&visitor) {
                l2.push(visitor);
            }
        }

        // 1) Roleblockers: Mafia Roleblocker first, then Town Roleblocker.
        for role in [Role::MafiaRoleblocker, Role::TownRoleblocker] {
            for p in snapshot.iter().filter(|p| p.alive && p.role == role) {
                if blocked.contains(&p.id) {
                    continue;
                }
                if let Some(t) = p.night_target {
                    if alive(t) && t != p.id {
                        blocked.insert(t);
                        add_visit(p.id, t, &mut visits, &mut target_visitors);
                    }
                }
            }
        }

        // 2) Framer
        let mut framed: Option<u32> = None;
        for p in snapshot.iter().filter(|p| p.alive && p.role == Role::Framer) {
            if blocked.contains(&p.id) {
                continue;
            }
            if let Some(t) = p.night_target {
                if alive(t) {
                    framed = Some(t);
                    add_visit(p.id, t, &mut visits, &mut target_visitors);
                }
            }
        }

        // 4) Protection
        let mut heal: Option<u32> = None;
        let mut guard: Option<u32> = None;
        let mut guard_id: Option<u32> = None;
        for p in snapshot.iter().filter(|p| p.alive && p.role == Role::Doctor) {
            if blocked.contains(&p.id) {
                continue;
            }
            if let Some(t) = p.night_target {
                if alive(t) {
                    heal = Some(t);
                    add_visit(p.id, t, &mut visits, &mut target_visitors);
                }
            }
        }
        for p in snapshot.iter().filter(|p| p.alive && p.role == Role::Bodyguard) {
            if blocked.contains(&p.id) {
                continue;
            }
            if let Some(t) = p.night_target {
                if alive(t) && t != p.id {
                    guard = Some(t);
                    guard_id = Some(p.id);
                    add_visit(p.id, t, &mut visits, &mut target_visitors);
                }
            }
        }

        // 5) Mafia collective kill vote (living, unblocked Mafia only).
        let mut mafia_votes: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut any_mafia_vote = false;
        for p in snapshot.iter().filter(|p| p.alive && p.role.is_mafia() && !blocked.contains(&p.id)) {
            if let Some(t) = p.mafia_vote {
                any_mafia_vote = true;
                if let Some(tp) = find(t) {
                    if tp.alive && !tp.role.is_mafia() {
                        mafia_votes.entry(t).or_default().push(p.id);
                    }
                }
            }
        }
        let mut mafia_target: Option<u32> = None;
        if !mafia_votes.is_empty() {
            let max_v = mafia_votes.values().map(|v| v.len()).max().unwrap_or(0);
            let top: Vec<u32> = mafia_votes.iter().filter(|(_, v)| v.len() == max_v).map(|(k, _)| *k).collect();
            if top.len() == 1 {
                let t = top[0];
                mafia_target = Some(t);
                let mut vs: Vec<u32> = mafia_votes.get(&t).cloned().unwrap_or_default();
                vs.sort();
                let killer = vs.iter().copied().find(|id| find(*id).map(|p| p.role == Role::Mafioso).unwrap_or(false)).unwrap_or(vs[0]);
                add_visit(killer, t, &mut visits, &mut target_visitors);
            }
        }

        // 6) Independent killing roles
        enum Src {
            Mafia,
            Vigilante,
            SerialKiller,
        }
        let mut attacks: Vec<(Src, u32)> = Vec::new();
        if let Some(t) = mafia_target {
            attacks.push((Src::Mafia, t));
        }
        let mut shot_fired: Option<u32> = None;
        for p in snapshot.iter().filter(|p| p.alive && p.role == Role::Vigilante) {
            if blocked.contains(&p.id) || p.shots_left == 0 {
                continue;
            }
            if let Some(t) = p.night_target {
                if alive(t) && t != p.id {
                    attacks.push((Src::Vigilante, t));
                    add_visit(p.id, t, &mut visits, &mut target_visitors);
                    shot_fired = Some(p.id);
                }
            }
        }
        for p in snapshot.iter().filter(|p| p.alive && p.role == Role::SerialKiller) {
            if blocked.contains(&p.id) {
                continue;
            }
            if let Some(t) = p.night_target {
                if alive(t) && t != p.id {
                    attacks.push((Src::SerialKiller, t));
                    add_visit(p.id, t, &mut visits, &mut target_visitors);
                }
            }
        }
        let mut doused_tonight: Vec<(u32, u32)> = Vec::new(); // (arsonist, target)
        let mut ignited = false;
        for p in snapshot.iter().filter(|p| p.alive && p.role == Role::Arsonist) {
            if blocked.contains(&p.id) {
                continue;
            }
            if p.ignite {
                if snapshot.iter().any(|q| q.alive && q.doused) {
                    ignited = true;
                }
            } else if let Some(t) = p.night_target {
                if alive(t) && t != p.id {
                    doused_tonight.push((p.id, t));
                    add_visit(p.id, t, &mut visits, &mut target_visitors);
                }
            }
        }

        // 3) Investigation results (computed against the final framed / visit data).
        let mut notes: HashMap<u32, Vec<String>> = HashMap::new();
        fn note(notes: &mut HashMap<u32, Vec<String>>, who: u32, s: String) {
            notes.entry(who).or_default().push(s);
        }
        for p in snapshot.iter().filter(|p| p.alive) {
            match p.role {
                Role::Detective => {
                    if blocked.contains(&p.id) {
                        note(&mut notes, p.id, format!("Night {}: You were roleblocked. Your investigation failed silently.", day));
                    } else if let Some(t) = p.night_target {
                        if let Some(tp) = find(t) {
                            let appears = if framed == Some(t) {
                                true
                            } else if tp.role == Role::Godfather {
                                false
                            } else {
                                tp.role.is_mafia()
                            };
                            note(&mut notes, p.id, format!("Night {}: You investigated {}. Result: {}.", day, nm(names, t), if appears { "MAFIA" } else { "Not Mafia" }));
                        }
                    }
                }
                Role::Consigliere => {
                    if blocked.contains(&p.id) {
                        note(&mut notes, p.id, format!("Night {}: You were roleblocked. Your investigation failed silently.", day));
                    } else if let Some(t) = p.night_target {
                        if let Some(tp) = find(t) {
                            note(&mut notes, p.id, format!("Night {}: {} is the {}.", day, nm(names, t), tp.role.name()));
                        }
                    }
                }
                Role::Tracker => {
                    if blocked.contains(&p.id) {
                        note(&mut notes, p.id, format!("Night {}: You were roleblocked. You saw nothing.", day));
                    } else if let Some(t) = p.night_target {
                        let v = visits.get(&t).cloned().unwrap_or_default();
                        if v.is_empty() {
                            note(&mut notes, p.id, format!("Night {}: {} visited nobody.", day, nm(names, t)));
                        } else {
                            let list: Vec<String> = v.iter().map(|x| nm(names, *x)).collect();
                            note(&mut notes, p.id, format!("Night {}: {} visited {}.", day, nm(names, t), list.join(", ")));
                        }
                    }
                }
                Role::Watcher => {
                    if blocked.contains(&p.id) {
                        note(&mut notes, p.id, format!("Night {}: You were roleblocked. You saw nothing.", day));
                    } else if let Some(t) = p.night_target {
                        let v = target_visitors.get(&t).cloned().unwrap_or_default();
                        if v.is_empty() {
                            note(&mut notes, p.id, format!("Night {}: Nobody visited {}.", day, nm(names, t)));
                        } else {
                            let list: Vec<String> = v.iter().map(|x| nm(names, *x)).collect();
                            note(&mut notes, p.id, format!("Night {}: Visitors to {}: {}.", day, nm(names, t), list.join(", ")));
                        }
                    }
                }
                Role::Psychic => {
                    if blocked.contains(&p.id) {
                        note(&mut notes, p.id, format!("Night {}: You were roleblocked. No clue tonight.", day));
                    } else {
                        let clue = psychic_clue(&snapshot, names, rng);
                        note(&mut notes, p.id, format!("Night {}: {}", day, clue));
                    }
                }
                Role::Doctor | Role::Bodyguard | Role::Vigilante | Role::TownRoleblocker | Role::Framer | Role::MafiaRoleblocker | Role::SerialKiller | Role::Arsonist | Role::Janitor => {
                    if blocked.contains(&p.id) {
                        note(&mut notes, p.id, format!("Night {}: You were roleblocked. Your Night action failed silently.", day));
                    }
                }
                _ => {}
            }
        }

        // 7) Resolve protection, bodyguard sacrifice and attacks.
        let mut deaths: HashMap<u32, &'static str> = HashMap::new();
        let mut mafia_killed: Option<u32> = None;
        let mut healed_targets: Vec<u32> = Vec::new();
        let mut guarded_targets: Vec<u32> = Vec::new();
        for (src, t) in &attacks {
            if heal == Some(*t) {
                healed_targets.push(*t);
                continue;
            }
            if guard == Some(*t) {
                if let Some(g) = guard_id {
                    deaths.entry(g).or_insert("bodyguard");
                }
                guarded_targets.push(*t);
                continue;
            }
            let cause = match src {
                Src::Mafia => "mafia",
                Src::Vigilante => "vigilante",
                Src::SerialKiller => "serial_killer",
            };
            deaths.entry(*t).or_insert(cause);
            if matches!(src, Src::Mafia) {
                mafia_killed = Some(*t);
            }
        }
        if ignited {
            let doused_ids: Vec<u32> = snapshot.iter().filter(|p| p.alive && p.doused).map(|p| p.id).collect();
            for id in doused_ids {
                deaths.entry(id).or_insert("arsonist");
            }
        }

        // 8) Janitor concealment (only for a victim that actually died from the Mafia kill).
        let janitor_hidden: Option<u32> = if let Some(victim) = mafia_killed {
            if deaths.get(&victim) == Some(&"mafia") {
                snapshot
                    .iter()
                    .find(|p| p.alive && p.role == Role::Janitor && !blocked.contains(&p.id) && p.janitor_left > 0 && p.night_target == Some(victim))
                    .map(|j| j.id)
            } else {
                None
            }
        } else {
            None
        };

        // Private outcome notes
        if let Some(t) = mafia_target {
            let line = if deaths.contains_key(&t) {
                format!("Night {}: The Mafia eliminated {}.", day, nm(names, t))
            } else {
                format!("Night {}: The Mafia tried to eliminate {}, but they survived.", day, nm(names, t))
            };
            for p in snapshot.iter().filter(|p| p.alive && p.role.is_mafia() && !blocked.contains(&p.id) && p.mafia_vote == Some(t)) {
                note(&mut notes, p.id, line.clone());
            }
        } else if any_mafia_vote && !mafia_votes.is_empty() {
            for p in snapshot.iter().filter(|p| p.alive && p.role.is_mafia() && !blocked.contains(&p.id)) {
                note(&mut notes, p.id, format!("Night {}: The Mafia's kill vote was tied, so nobody was eliminated.", day));
            }
        }
        if let Some(g) = guard_id {
            if deaths.get(&g) == Some(&"bodyguard") {
                let target = guard.map(|t| nm(names, t)).unwrap_or_default();
                note(&mut notes, g, format!("Night {}: You died protecting {}.", day, target));
            }
        }
        if let Some(j) = janitor_hidden {
            if let Some(v) = mafia_killed {
                note(&mut notes, j, format!("Night {}: You cleaned up the scene. {}'s role was hidden.", day, nm(names, v)));
            }
        }
        for v in &healed_targets {
            if let Some(doc) = snapshot.iter().find(|p| p.alive && p.role == Role::Doctor && p.night_target == Some(*v) && !blocked.contains(&p.id)) {
                note(&mut notes, doc.id, format!("Night {}: You saved {} from an attack!", day, nm(names, *v)));
            }
        }
        for &(a, t) in &doused_tonight {
            if !ignited {
                note(&mut notes, a, format!("Night {}: You doused {}.", day, nm(names, t)));
            }
        }

        // Apply deaths.
        let mut dead_ids: Vec<u32> = deaths.keys().copied().collect();
        dead_ids.sort();
        for id in &dead_ids {
            let cause = deaths[id];
            let concealed = janitor_hidden.is_some() && Some(*id) == mafia_killed && cause == "mafia";
            if let Some(p) = self.players.iter_mut().find(|p| p.id == *id) {
                p.alive = false;
                p.doused = false;
                p.revealed = cfg.reveal_roles && !concealed;
            }
        }
        if let Some(j) = janitor_hidden {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == j) {
                p.janitor_left = p.janitor_left.saturating_sub(1);
            }
        }
        if let Some(v) = shot_fired {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == v) {
                p.shots_left = p.shots_left.saturating_sub(1);
            }
        }
        // Arsonist douse / clear after ignition.
        if ignited {
            for p in self.players.iter_mut() {
                p.doused = false;
            }
            for p in snapshot.iter().filter(|p| p.alive && p.role == Role::Arsonist && p.ignite && !blocked.contains(&p.id)) {
                let killed = snapshot.iter().filter(|q| q.alive && q.doused).count();
                note(&mut notes, p.id, format!("Night {}: You ignited! {} doused player{} burned.", day, killed, if killed == 1 { "" } else { "s" }));
            }
        } else {
            for &(_, t) in &doused_tonight {
                if let Some(tp) = self.players.iter_mut().find(|q| q.id == t) {
                    if tp.alive {
                        tp.doused = true;
                    }
                }
            }
            for p in snapshot.iter().filter(|p| p.alive && p.role == Role::Arsonist && p.ignite && !blocked.contains(&p.id)) {
                note(&mut notes, p.id, format!("Night {}: Ignite failed — nobody is doused.", day));
            }
        }
        // Doctor's consecutive-night memory: only when the protection succeeded.
        for p in self.players.iter_mut() {
            if p.role == Role::Doctor && p.alive {
                if let Some(src) = snapshot.iter().find(|q| q.id == p.id) {
                    if !blocked.contains(&p.id) {
                        if let Some(t) = src.night_target {
                            if alive(t) {
                                p.last_protected = Some(t);
                            }
                        }
                    }
                }
            }
        }
        // Executioner: target died in any way that is not a Day vote -> quietly becomes a Survivor.
        let dead_set: HashSet<u32> = dead_ids.iter().copied().collect();
        for p in self.players.iter_mut() {
            if p.role == Role::Executioner && p.alive {
                if let Some(t) = p.executioner_target {
                    if dead_set.contains(&t) {
                        p.executioner_target = None;
                        p.notes.push(format!("Night {}: Your target died another way. You are now a Survivor — stay alive until the end to win.", day));
                    }
                }
            }
        }
        for (id, lines) in notes {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
                p.notes.extend(lines);
            }
        }

        // Public morning report.
        let mut report: Vec<String> = Vec::new();
        if dead_ids.is_empty() {
            report.push("No one died last night.".into());
        }
        for id in &dead_ids {
            let cause = deaths[id];
            let role = snapshot.iter().find(|p| p.id == *id).map(|p| p.role).unwrap_or(Role::Villager);
            let concealed = janitor_hidden.is_some() && Some(*id) == mafia_killed && cause == "mafia";
            let mut line = format!("{} was found dead last night.", nm(names, *id));
            if cfg.reveal_roles {
                if concealed {
                    line.push_str(" Their role was hidden — the Janitor cleaned the scene.");
                } else {
                    line.push_str(&format!(" They were the {}.", role.name()));
                }
            }
            report.push(line);
        }
        self.morning_report = report;
        for p in self.players.iter_mut() {
            p.night_target = None;
            p.mafia_vote = None;
            p.ignite = false;
        }
        self.mafia_bot_target = None;
    }

    /// Push the public morning report into the log and public chat.
    pub fn announce_morning(&mut self) {
        let report = self.morning_report.clone();
        for line in &report {
            self.log("day", line.clone());
            self.chat.push(ChatMsg::system(line.clone(), "public"));
        }
    }

    /// Begin the Day discussion phase. Call `announce_morning` first to publish the night report.
    pub fn begin_discussion(&mut self, names: &HashMap<u32, String>) {
        self.phase = Phase::Discussion;
        self.phase_seq += 1;
        if self.cfg.mayor_public {
            let reveal: Vec<u32> = self.players.iter().filter(|p| p.alive && p.role == Role::Mayor && !p.mayor_revealed).map(|p| p.id).collect();
            for id in reveal {
                if let Some(p) = self.player_mut(id) {
                    p.mayor_revealed = true;
                }
                let line = format!("{} has revealed themselves as the Mayor! Their vote counts twice.", nm(names, id));
                self.log("day", line.clone());
                self.chat.push(ChatMsg::system(line, "public"));
            }
        }
        let d = self.day;
        self.log("day", format!("Day {} begins. Discuss and find the Mafia.", d));
    }

    pub fn begin_voting(&mut self) {
        self.phase = Phase::Voting;
        self.phase_seq += 1;
        self.votes.clear();
        self.last_tallies.clear();
        self.vote_report = None;
        let d = self.day;
        self.log("vote", format!("Day {} vote begins.", d));
        self.chat.push(ChatMsg::system(format!("Voting has begun for Day {}. Vote for a living player or Skip.", d), "public"));
    }

    /// Tally votes, eliminate a player if they have a strict majority. Returns true if someone was eliminated.
    pub fn end_voting(&mut self, cfg: &RoomConfig, names: &HashMap<u32, String>) -> bool {
        let living: Vec<u32> = self.alive_ids();
        let n = living.len();
        let weight = |voter: u32| -> u32 {
            match self.player(voter) {
                Some(p) if p.role == Role::Mayor => 2,
                _ => 1,
            }
        };
        let mut tallies: HashMap<Option<u32>, u32> = HashMap::new();
        let mut voters: HashMap<Option<u32>, Vec<u32>> = HashMap::new();
        for (voter, target) in self.votes.clone() {
            if !living.contains(&voter) {
                continue;
            }
            let w = weight(voter);
            match target {
                Some(t) if living.contains(&t) && t != voter => {
                    *tallies.entry(Some(t)).or_insert(0) += w;
                    voters.entry(Some(t)).or_default().push(voter);
                }
                _ => {
                    *tallies.entry(None).or_insert(0) += w;
                    voters.entry(None).or_default().push(voter);
                }
            }
        }
        let mut list: Vec<(Option<u32>, u32)> = tallies.iter().map(|(k, v)| (*k, *v)).collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        self.last_tallies = list.clone();
        let threshold: u32 = (n / 2 + 1) as u32;
        let skip_tally = *tallies.get(&None).unwrap_or(&0);
        let mut majority_players: Vec<(u32, u32)> = list.iter().filter(|(k, v)| k.is_some() && *v >= threshold).map(|(k, v)| (k.unwrap(), *v)).collect();
        majority_players.sort_by(|a, b| b.1.cmp(&a.1));

        let mut eliminated: Option<u32> = None;
        let reason: &str;
        if n == 0 {
            reason = "No one is left to vote.";
        } else if skip_tally >= threshold {
            reason = "Skip received the required votes — nobody is eliminated.";
        } else if majority_players.len() == 1 {
            eliminated = Some(majority_players[0].0);
            reason = "";
        } else if majority_players.len() > 1 {
            reason = "The vote was tied — nobody is eliminated.";
        } else {
            reason = "No player received a majority — nobody is eliminated.";
        }
        let tally_text = if list.is_empty() {
            "no votes were cast".to_string()
        } else {
            list.iter()
                .map(|(k, v)| match k {
                    Some(id) => format!("{} {}", nm(names, *id), v),
                    None => format!("Skip {}", v),
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let report: String;
        if let Some(id) = eliminated {
            let votes_n = majority_players[0].1;
            report = format!("Vote result: {} was eliminated with {} of {} votes. ({})", nm(names, id), votes_n, n, tally_text);
            let role = self.player(id).map(|p| p.role).unwrap_or(Role::Villager);
            let reveal = cfg.reveal_roles;
            let mut sys = format!("{} was eliminated by the town's vote.", nm(names, id));
            if reveal {
                sys.push_str(&format!(" They were the {}.", role.name()));
            }
            if let Some(p) = self.player_mut(id) {
                p.alive = false;
                p.doused = false;
                p.revealed = reveal;
            }
            self.log("vote", sys.clone());
            self.chat.push(ChatMsg::system(sys, "public"));
            if role == Role::Jester {
                let line = format!("{} was the Jester and wins personally! The game continues.", nm(names, id));
                self.grant_personal_win(id, "Jester — voted out by the town");
                self.log("vote", line.clone());
                self.chat.push(ChatMsg::system(line, "public"));
            }
            let execs: Vec<u32> = self
                .players
                .iter()
                .filter(|p| p.alive && p.role == Role::Executioner && p.executioner_target == Some(id) && p.personal_win.is_none())
                .map(|p| p.id)
                .collect();
            for e in execs {
                let line = format!("{} was the Executioner, got their target eliminated by vote, and wins personally!", nm(names, e));
                self.grant_personal_win(e, "Executioner — target voted out");
                self.log("vote", line.clone());
                self.chat.push(ChatMsg::system(line, "public"));
            }
        } else {
            report = format!("Vote result: {} ({})", reason, tally_text);
            self.log("vote", report.clone());
            self.chat.push(ChatMsg::system(format!("Vote result: {}", reason), "public"));
        }
        self.vote_report = Some(report);
        self.votes.clear();
        eliminated.is_some()
    }

    pub fn grant_personal_win(&mut self, id: u32, label: &str) {
        if let Some(p) = self.player_mut(id) {
            if p.personal_win.is_none() {
                p.personal_win = Some(label.to_string());
                self.personal_wins.push((id, label.to_string()));
            }
        }
    }

    /// Returns Some(winner_key) when the game is over.
    pub fn check_win(&mut self) -> Option<String> {
        if self.finished {
            return self.winner.clone();
        }
        let alive: Vec<&MafiaPlayer> = self.players.iter().filter(|p| p.alive).collect();
        let total = alive.len();
        let mafia = alive.iter().filter(|p| p.role.is_mafia()).count();
        let sk = alive.iter().filter(|p| p.role == Role::SerialKiller).count();
        let ars = alive.iter().filter(|p| p.role == Role::Arsonist).count();
        let town = alive.iter().filter(|p| p.role.team() == Team::Town).count();
        let winner: Option<&'static str> = if total == 0 {
            Some("Nobody")
        } else if total == 1 {
            let r = alive[0].role;
            if r == Role::SerialKiller {
                Some("SerialKiller")
            } else if r == Role::Arsonist {
                Some("Arsonist")
            } else if r.is_mafia() {
                Some("Mafia")
            } else if r.team() == Team::Town {
                Some("Town")
            } else {
                Some("Nobody")
            }
        } else if mafia == 0 && sk == 0 && ars == 0 {
            if town > 0 {
                Some("Town")
            } else {
                Some("Nobody")
            }
        } else if mafia > 0 && mafia >= total - mafia {
            Some("Mafia")
        } else {
            None
        };
        if let Some(w) = winner {
            self.finish(w);
            self.winner.clone()
        } else {
            None
        }
    }

    fn finish(&mut self, winner: &str) {
        self.finished = true;
        self.phase = Phase::Ended;
        self.phase_seq += 1;
        let label = match winner {
            "Town" => "Town wins!",
            "Mafia" => "Mafia wins!",
            "SerialKiller" => "Serial Killer wins!",
            "Arsonist" => "Arsonist wins!",
            _ => "Nobody wins — the game fizzled out.",
        };
        self.winner = Some(winner.to_string());
        self.winner_label = Some(label.to_string());
        let ids: Vec<u32> = self.players.iter().filter(|p| p.alive).map(|p| p.id).collect();
        for id in ids {
            let is_surv = self
                .player(id)
                .map(|p| p.role == Role::Survivor || (p.role == Role::Executioner && p.executioner_target.is_none() && p.personal_win.is_none()))
                .unwrap_or(false);
            if is_surv {
                self.grant_personal_win(id, "Survivor — still alive at the end");
            }
        }
        for p in self.players.iter_mut() {
            p.revealed = true;
        }
        self.log("end", label.to_string());
        self.chat.push(ChatMsg::system(label.to_string(), "public"));
    }

    // --------------------------------------------------------------- actions
    fn allowed_for(&self, p: &MafiaPlayer, cfg: &RoomConfig) -> (Vec<u32>, bool) {
        let living: Vec<u32> = self.alive_ids();
        let others: Vec<u32> = living.iter().copied().filter(|id| *id != p.id).collect();
        let non_mafia: Vec<u32> = others.iter().copied().filter(|id| self.player(*id).map(|q| !q.role.is_mafia()).unwrap_or(false)).collect();
        let mut ignite_ok = false;
        let targets = match p.role {
            Role::Detective | Role::Tracker | Role::Watcher | Role::Bodyguard | Role::Vigilante | Role::SerialKiller | Role::TownRoleblocker | Role::MafiaRoleblocker => {
                if p.role == Role::Vigilante && p.shots_left == 0 {
                    vec![]
                } else {
                    others
                }
            }
            Role::Doctor => {
                let mut v = living.clone();
                if !cfg.doctor_self_protect {
                    v.retain(|id| *id != p.id);
                }
                if !cfg.doctor_repeat_protect {
                    if let Some(last) = p.last_protected {
                        v.retain(|id| *id != last);
                    }
                }
                v
            }
            Role::Framer | Role::Consigliere => non_mafia,
            Role::Janitor => {
                if p.janitor_left > 0 {
                    non_mafia
                } else {
                    vec![]
                }
            }
            Role::Arsonist => {
                ignite_ok = self.any_living_doused();
                others
            }
            _ => vec![],
        };
        (targets, ignite_ok)
    }

    /// Public wrapper for bots: valid Night targets for a player and whether they can ignite.
    pub fn allowed_targets_for(&self, id: u32) -> (Vec<u32>, bool) {
        match self.player(id) {
            Some(p) if p.alive => {
                let cfg = self.cfg.clone();
                self.allowed_for(p, &cfg)
            }
            _ => (Vec::new(), false),
        }
    }

    pub fn action_kind_of(&self, p: &MafiaPlayer) -> &'static str {
        match p.role {
            Role::Detective => "investigate",
            Role::Doctor => "protect",
            Role::Bodyguard => "protect",
            Role::Vigilante => "shoot",
            Role::Tracker => "track",
            Role::Watcher => "watch",
            Role::TownRoleblocker => "block",
            Role::MafiaRoleblocker => "block",
            Role::Framer => "frame",
            Role::Consigliere => "examine",
            Role::Janitor => "conceal",
            Role::SerialKiller => "kill",
            Role::Arsonist => "douse",
            _ => "",
        }
    }

    pub fn prompt_for(&self, p: &MafiaPlayer, cfg: &RoomConfig) -> String {
        match p.role {
            Role::Detective => "Choose a player to investigate.".into(),
            Role::Doctor => {
                if cfg.doctor_self_protect {
                    "Choose a player to protect tonight (you may protect yourself).".into()
                } else {
                    "Choose another player to protect tonight.".into()
                }
            }
            Role::Bodyguard => "Choose another player to guard with your life.".into(),
            Role::Vigilante => {
                if p.shots_left == 0 {
                    "You are out of bullets. You have no Night action.".into()
                } else {
                    format!("Choose a player to shoot, or hold fire. ({} shot{} left)", p.shots_left, if p.shots_left == 1 { "" } else { "s" })
                }
            }
            Role::Tracker => "Choose a player to follow tonight.".into(),
            Role::Watcher => "Choose a player to watch tonight.".into(),
            Role::TownRoleblocker => "Choose a player whose Night ability will fail.".into(),
            Role::MafiaRoleblocker => "Choose a player whose Night ability will fail. You also vote on the Mafia kill below.".into(),
            Role::Framer => "Choose a player who will appear as Mafia to the Detective tonight. Then vote on the Mafia kill below.".into(),
            Role::Consigliere => "Choose a player to investigate for their exact role. Then vote on the Mafia kill below.".into(),
            Role::Janitor => {
                if p.janitor_left == 0 {
                    "You have no clean-ups left. Vote on the Mafia kill below.".into()
                } else {
                    format!("Choose the player the Mafia should clean if they die tonight ({} use{} left). Then vote on the kill below.", p.janitor_left, if p.janitor_left == 1 { "" } else { "s" })
                }
            }
            Role::SerialKiller => "Choose a player to eliminate tonight.".into(),
            Role::Arsonist => {
                if self.any_living_doused() {
                    "Douse one player — or ignite to kill every living doused player.".into()
                } else {
                    "Choose a player to douse in gasoline.".into()
                }
            }
            _ => String::new(),
        }
    }

    pub fn submit_night_action(&mut self, id: u32, target: Option<u32>, value: Option<&str>) -> Result<(), String> {
        if self.phase != Phase::Night {
            return Err("Night actions are closed.".into());
        }
        let cfg = self.cfg.clone();
        let p = self.player(id).cloned().ok_or("You are not in this game.")?;
        if !p.alive {
            return Err("Dead players cannot act.".into());
        }
        let (allowed, ignite_ok) = self.allowed_for(&p, &cfg);
        let kind = self.action_kind_of(&p);
        if p.role == Role::Arsonist && value == Some("ignite") {
            if !ignite_ok {
                return Err("Nobody is doused yet — there is nothing to ignite.".into());
            }
            let pm = self.player_mut(id).unwrap();
            pm.ignite = true;
            pm.night_target = None;
            return Ok(());
        }
        if kind.is_empty() && !p.role.is_mafia() {
            return Err("Your role has no Night action.".into());
        }
        if p.role == Role::Janitor && kind.is_empty() {
            // no clean-ups left; only the mafia vote remains usable
            return Err("You have no clean-ups left.".into());
        }
        match target {
            None => {
                if kind.is_empty() {
                    return Err("Your role has no Night action.".into());
                }
                let pm = self.player_mut(id).unwrap();
                pm.night_target = None;
                pm.ignite = false;
                Ok(())
            }
            Some(t) => {
                if kind.is_empty() {
                    return Err("Your role has no Night action.".into());
                }
                if p.role == Role::Janitor && p.janitor_left == 0 {
                    return Err("You have no clean-ups left.".into());
                }
                if !allowed.contains(&t) {
                    return Err("That is not a valid target for your action tonight.".into());
                }
                let pm = self.player_mut(id).unwrap();
                pm.night_target = Some(t);
                pm.ignite = false;
                Ok(())
            }
        }
    }

    pub fn submit_mafia_vote(&mut self, id: u32, target: Option<u32>) -> Result<(), String> {
        if self.phase != Phase::Night {
            return Err("The Mafia only votes at Night.".into());
        }
        let p = self.player(id).cloned().ok_or("You are not in this game.")?;
        if !p.alive || !p.role.is_mafia() {
            return Err("Only living Mafia members can vote on the Night kill.".into());
        }
        match target {
            None => {
                self.player_mut(id).unwrap().mafia_vote = None;
                Ok(())
            }
            Some(t) => {
                let tp = self.player(t).ok_or("Unknown target.")?;
                if !tp.alive {
                    return Err("You can only target a living player.".into());
                }
                if tp.role.is_mafia() || t == id {
                    return Err("The Mafia cannot vote to kill one of their own.".into());
                }
                self.player_mut(id).unwrap().mafia_vote = Some(t);
                Ok(())
            }
        }
    }

    pub fn submit_day_vote(&mut self, id: u32, target: Option<u32>) -> Result<(), String> {
        if self.phase != Phase::Voting {
            return Err("Voting is not open.".into());
        }
        let p = self.player(id).cloned().ok_or("You are not in this game.")?;
        if !p.alive {
            return Err("Dead players cannot vote.".into());
        }
        if let Some(t) = target {
            let tp = self.player(t).ok_or("Unknown target.")?;
            if !tp.alive {
                return Err("You can only vote for a living player.".into());
            }
            if t == id {
                return Err("You cannot vote for yourself. Choose Skip to abstain.".into());
            }
        }
        self.votes.insert(id, target);
        if self.cfg.public_votes {
            // nothing extra to store; view derives public votes from self.votes
        }
        Ok(())
    }

    // ------------------------------------------------------------------ views
    #[allow(clippy::too_many_arguments)]
    pub fn view_for(
        &self,
        viewer: u32,
        cfg: &RoomConfig,
        remaining_ms: i64,
        phase_ms: i64,
        can_act: bool,
        is_host: bool,
        paused: Option<&str>,
        host: u32,
        names: &HashMap<u32, String>,
        offline: &HashSet<u32>,
    ) -> MafiaView {
        let mut v = MafiaView::default();
        let me = match self.player(viewer) {
            Some(p) => p.clone(),
            None => return v,
        };
        let _ = names;
        v.day = self.day;
        v.phase = match self.phase {
            Phase::Night => "night",
            Phase::Discussion => "discussion",
            Phase::Voting => "voting",
            Phase::Ended => "ended",
        }
        .into();
        v.remaining_ms = remaining_ms.max(0);
        v.phase_ms = phase_ms.max(1);
        v.role = me.role;
        v.team = me.role.team_name().into();
        v.role_desc = me.role.description().into();
        v.role_short = me.role.short().into();
        v.alive = me.alive;
        v.notes = me.notes.clone();
        v.shots_left = me.shots_left;
        v.janitor_left = me.janitor_left;
        v.executioner_target = me.executioner_target;
        v.personal_win = me.personal_win.clone();
        v.your_night_target = me.night_target;
        v.your_mafia_vote = me.mafia_vote;
        v.your_ignite = me.ignite;
        v.your_vote = self.votes.get(&viewer).cloned();
        v.reveal_roles = cfg.reveal_roles;
        v.public_votes = cfg.public_votes;
        v.paused = paused.map(|s| s.to_string());
        v.finished = self.finished;
        v.winner = self.winner.clone();
        v.winner_label = self.winner_label.clone();
        v.personal_wins = self.personal_wins.clone();
        v.phase_seq = self.phase_seq;
        v.morning_report = self.morning_report.clone();
        v.vote_report = self.vote_report.clone();
        v.log = self.log.clone();
        v.living_count = self.living_count() as u32;
        v.host_id = host;
        v.total_days = self.day;
        v.dead_chat_enabled = cfg.dead_chat;
        v.medium_enabled = cfg.medium_enabled;

        let viewer_is_mafia = me.role.is_mafia();
        let viewer_is_mason = me.role == Role::Mason;
        let role_known = |p: &MafiaPlayer| -> bool {
            if self.finished || p.id == viewer || p.revealed {
                return true;
            }
            if viewer_is_mafia && p.role.is_mafia() && p.alive {
                return true;
            }
            if viewer_is_mason && p.role == Role::Mason && p.alive {
                return true;
            }
            false
        };

        // Team knowledge
        if me.alive && viewer_is_mafia {
            let mates: Vec<(u32, Role)> = self.players.iter().filter(|p| p.alive && p.role.is_mafia()).map(|p| (p.id, p.role)).collect();
            v.mafia_roster = mates.clone();
            v.teammates = mates.iter().filter(|(id, _)| *id != viewer).map(|(id, _)| *id).collect();
            v.team_label = "Your Mafia team".into();
        } else if me.alive && viewer_is_mason {
            let mates: Vec<u32> = self.players.iter().filter(|p| p.alive && p.role == Role::Mason && p.id != viewer).map(|p| p.id).collect();
            v.team_label = "Your fellow Masons".into();
            v.teammates = mates;
        }

        // Night action info
        if self.phase == Phase::Night && me.alive && !self.finished {
            let kind = self.action_kind_of(&me);
            if !kind.is_empty() {
                let (allowed, ignite_ok) = self.allowed_for(&me, cfg);
                v.action_kind = kind.to_string();
                v.allow_no_action = true;
                v.allowed_targets = allowed;
                v.can_ignite = ignite_ok;
                v.action_prompt = self.prompt_for(&me, cfg);
                if me.role == Role::Vigilante && me.shots_left == 0 {
                    v.allow_no_action = false;
                    v.allowed_targets.clear();
                    v.action_prompt = "You are out of bullets. You have no Night action.".into();
                }
                if me.role == Role::Janitor && me.janitor_left == 0 {
                    v.allow_no_action = false;
                    v.allowed_targets.clear();
                    v.action_prompt = "You have no clean-ups left. Vote on the Mafia kill below.".into();
                }
                if v.allowed_targets.is_empty() && !ignite_ok {
                    v.allow_no_action = false;
                }
            }
            if viewer_is_mafia && can_act {
                v.can_mafia_vote = true;
                v.allowed_mafia_targets = self.players.iter().filter(|p| p.alive && !p.role.is_mafia()).map(|p| p.id).collect();
            }
        }
        v.can_act = me.alive && can_act && !self.finished;
        v.can_skip_vote = self.phase == Phase::Voting && me.alive && can_act;
        if self.phase == Phase::Voting {
            v.voting_allowed = self.alive_ids();
        }
        v.can_skip_discussion = is_host && self.phase == Phase::Discussion && !self.finished;

        // Chat visibility
        v.chat_allowed = me.alive && can_act && matches!(self.phase, Phase::Discussion | Phase::Voting);
        v.chat = self.chat.clone();
        let is_dead_town = !me.alive && me.role.team() == Team::Town;
        v.can_side_chat_dead = !me.alive && cfg.dead_chat;
        if !me.alive && cfg.dead_chat {
            v.dead_chat = self.dead_chat.clone();
        }
        let seance_on = cfg.medium_enabled && self.phase == Phase::Night && !self.finished;
        v.can_side_chat_seance = seance_on && ((me.alive && me.role == Role::Medium) || is_dead_town);
        if v.can_side_chat_seance {
            v.seance_chat = self.seance_chat.clone();
        }
        let mafia_chat_visible = self.phase == Phase::Night && me.alive && viewer_is_mafia && !self.finished;
        if mafia_chat_visible {
            v.mafia_chat = self.mafia_chat.clone();
        }
        v.can_side_chat_mafia = mafia_chat_visible && can_act;

        // Votes visible to this viewer
        v.voted_ids = self.votes.keys().copied().collect();
        v.voted_ids.sort();
        let show_live = self.phase == Phase::Voting && cfg.public_votes;
        let (live_list, live_voters): (Vec<(Option<u32>, u32)>, HashMap<Option<u32>, Vec<u32>>) = if self.phase == Phase::Voting {
            let living: HashSet<u32> = self.alive_ids().into_iter().collect();
            let mut t: HashMap<Option<u32>, u32> = HashMap::new();
            let mut vs: HashMap<Option<u32>, Vec<u32>> = HashMap::new();
            for (voter, target) in &self.votes {
                if !living.contains(voter) {
                    continue;
                }
                let w = if self.player(*voter).map(|p| p.role == Role::Mayor).unwrap_or(false) { 2 } else { 1 };
                let key = match target {
                    Some(x) if living.contains(x) && x != voter => Some(*x),
                    _ => None,
                };
                *t.entry(key).or_insert(0) += w;
                vs.entry(key).or_default().push(*voter);
            }
            let mut l: Vec<(Option<u32>, u32)> = t.iter().map(|(k, w)| (*k, *w)).collect();
            l.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            (l, vs)
        } else {
            (Vec::new(), HashMap::new())
        };
        if self.phase == Phase::Voting {
            if show_live {
                v.tallies = live_list.clone();
            }
        } else {
            v.tallies = self.last_tallies.clone();
        }
        let can_see_individual_votes = show_live || matches!(self.phase, Phase::Discussion | Phase::Ended);

        for p in &self.players {
            let mut pv = MafiaPlayerView::default();
            pv.id = p.id;
            pv.alive = p.alive;
            pv.is_teammate = v.teammates.contains(&p.id);
            pv.revealed = p.revealed;
            pv.mayor = p.mayor_revealed;
            pv.role = if role_known(p) { Some(p.role) } else { None };
            pv.role_note = match pv.role {
                Some(r) => {
                    if p.id == viewer {
                        Some(format!("{} (you)", r.name()))
                    } else if p.revealed {
                        Some(r.name().to_string())
                    } else if viewer_is_mafia && p.role.is_mafia() {
                        Some(format!("Mafia · {}", p.role.name()))
                    } else if viewer_is_mason && p.role == Role::Mason {
                        Some("Mason".into())
                    } else {
                        None
                    }
                }
                None => None,
            };
            if can_see_individual_votes {
                pv.voted_for = Some(self.votes.get(&p.id).cloned().flatten());
            }
            if self.phase == Phase::Voting {
                if show_live {
                    pv.votes = live_list.iter().find(|(k, _)| *k == Some(p.id)).map(|(_, w)| *w);
                    pv.voters = Some(live_voters.get(&Some(p.id)).cloned().unwrap_or_default());
                }
            } else
            {
                pv.votes = self.last_tallies.iter().find(|(k, _)| *k == Some(p.id)).map(|(_, w)| *w);
                pv.voters = Some(self.votes.iter().filter(|(_, t)| **t == Some(p.id)).map(|(v, _)| *v).collect());
            }
            pv.has_won_personal = p.personal_win.clone();
            pv.doused = if me.role == Role::Arsonist { Some(p.doused) } else { None };
            pv.is_exec_target = me.role == Role::Executioner && me.executioner_target == Some(p.id);
            pv.disconnected = offline.contains(&p.id) && p.alive;
            pv.inactive = false;
            v.players.push(pv);
        }
        v
    }
}

/// Truthful but vague Psychic clue built from the real alive roster.
fn psychic_clue(snapshot: &[MafiaPlayer], names: &HashMap<u32, String>, rng: &mut Rng) -> String {
    let alive: Vec<&MafiaPlayer> = snapshot.iter().filter(|p| p.alive).collect();
    let mafia: Vec<u32> = alive.iter().filter(|p| p.role.is_mafia()).map(|p| p.id).collect();
    let non_mafia: Vec<u32> = alive.iter().filter(|p| !p.role.is_mafia()).map(|p| p.id).collect();
    let mut options: Vec<u8> = Vec::new();
    if !mafia.is_empty() && !non_mafia.is_empty() {
        options.extend_from_slice(&[0, 1, 2]);
    }
    if non_mafia.len() >= 3 {
        options.push(3);
    }
    if mafia.len() >= 1 && non_mafia.len() >= 2 {
        options.push(4);
    }
    if options.is_empty() {
        return format!("There are exactly {} living Mafia members.", mafia.len());
    }
    let r = options[rng.below(options.len())];
    let fmt_names = |ids: &[u32]| ids.iter().map(|i| nm(names, *i)).collect::<Vec<_>>().join(", ");
    match r {
        0 => {
            // At least one of three is Mafia.
            let m = mafia[rng.below(mafia.len())];
            let mut pool = non_mafia.clone();
            rng.shuffle(&mut pool);
            let mut trio = vec![m];
            trio.extend(pool.into_iter().take(2));
            rng.shuffle(&mut trio);
            format!("At least one of these players is Mafia: {}.", fmt_names(&trio))
        }
        1 => {
            let m = mafia[rng.below(mafia.len())];
            let t = non_mafia[rng.below(non_mafia.len())];
            let mut pair = vec![m, t];
            rng.shuffle(&mut pair);
            format!("Exactly one of {} and {} is Mafia.", nm(names, pair[0]), nm(names, pair[1]))
        }
        2 => format!("There are exactly {} living Mafia members right now.", mafia.len()),
        3 => {
            let mut pool = non_mafia.clone();
            rng.shuffle(&mut pool);
            format!("None of these players is Mafia: {}.", fmt_names(&pool.into_iter().take(3).collect::<Vec<_>>()))
        }
        _ => {
            let m = mafia[rng.below(mafia.len())];
            let mut pool = non_mafia.clone();
            rng.shuffle(&mut pool);
            let mut trio = vec![m];
            trio.extend(pool.into_iter().take(2));
            rng.shuffle(&mut trio);
            format!("Exactly one of these players is Mafia: {}.", fmt_names(&trio))
        }
    }
}
