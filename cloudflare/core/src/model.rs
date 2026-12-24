// Shared data model for the GameGG party server and client.
use serde::{Deserialize, Serialize};

pub const MAX_PLAYERS: usize = 20;
pub const MIN_MAFIA_PLAYERS: usize = 5;
pub const MIN_DRAW_PLAYERS: usize = 2;

// ---------------------------------------------------------------------------
// Avatar / player
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Avatar {
    pub color: u8,
    pub body: u8,
    pub hat: u8,
}
impl Default for Avatar {
    fn default() -> Self {
        Avatar { color: 0, body: 0, hat: 0 }
    }
}
pub const AVATAR_COLORS: [&str; 8] = ["#7C5CFF", "#22D3EE", "#3DDC97", "#FFC857", "#FF7A59", "#FF5D8F", "#5B8CFF", "#B388FF"];
pub const AVATAR_BODIES: [&str; 4] = ["Round", "Tall", "Star", "Cat"];
pub const AVATAR_HATS: [&str; 6] = ["None", "Cap", "Top hat", "Crown", "Halo", "Beanie"];

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct PlayerView {
    pub id: u32,
    pub name: String,
    pub avatar: Avatar,
    pub ready: bool,
    pub connected: bool,
    pub is_host: bool,
    pub is_bot: bool,
    pub inactive: bool,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct ChatMsg {
    /// Sender id; None for system messages.
    pub from: Option<u32>,
    pub name: String,
    pub text: String,
    /// "chat" | "system" | "correct" | "close" | "reveal" | "guessed_chat"
    pub kind: String,
    /// "party" | "public" | "dead" | "seance" | "mafia"
    pub channel: String,
}

impl ChatMsg {
    pub fn system(text: impl Into<String>, channel: &str) -> Self {
        ChatMsg { from: None, name: String::new(), text: text.into(), kind: "system".into(), channel: channel.into() }
    }
    pub fn chat(from: u32, name: impl Into<String>, text: impl Into<String>, channel: &str) -> Self {
        ChatMsg { from: Some(from), name: name.into(), text: text.into(), kind: "chat".into(), channel: channel.into() }
    }
    pub fn special(from: Option<u32>, name: impl Into<String>, text: impl Into<String>, kind: &str, channel: &str) -> Self {
        ChatMsg { from, name: name.into(), text: text.into(), kind: kind.into(), channel: channel.into() }
    }
}

// ---------------------------------------------------------------------------
// Roles
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    // Mafia
    Mafioso,
    Godfather,
    Consigliere,
    Framer,
    MafiaRoleblocker,
    Janitor,
    // Town (required)
    Detective,
    Doctor,
    Villager,
    // Town advanced
    Vigilante,
    Bodyguard,
    Mayor,
    Mason,
    Tracker,
    Watcher,
    TownRoleblocker,
    Medium,
    Psychic,
    // Neutral
    Jester,
    Survivor,
    SerialKiller,
    Executioner,
    Arsonist,
}

impl Default for Role {
    fn default() -> Self {
        Role::Villager
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Team {
    Town,
    Mafia,
    Neutral,
}

impl Role {
    pub fn team(self) -> Team {
        use Role::*;
        match self {
            Mafioso | Godfather | Consigliere | Framer | MafiaRoleblocker | Janitor => Team::Mafia,
            Jester | Survivor | SerialKiller | Executioner | Arsonist => Team::Neutral,
            _ => Team::Town,
        }
    }
    pub fn is_mafia(self) -> bool {
        self.team() == Team::Mafia
    }
    pub fn name(self) -> &'static str {
        use Role::*;
        match self {
            Mafioso => "Mafioso",
            Godfather => "Godfather",
            Consigliere => "Consigliere",
            Framer => "Framer",
            MafiaRoleblocker => "Mafia Roleblocker",
            Janitor => "Janitor",
            Detective => "Detective",
            Doctor => "Doctor",
            Villager => "Villager",
            Vigilante => "Vigilante",
            Bodyguard => "Bodyguard",
            Mayor => "Mayor",
            Mason => "Mason",
            Tracker => "Tracker",
            Watcher => "Watcher",
            TownRoleblocker => "Town Roleblocker",
            Medium => "Medium",
            Psychic => "Psychic",
            Jester => "Jester",
            Survivor => "Survivor",
            SerialKiller => "Serial Killer",
            Executioner => "Executioner",
            Arsonist => "Arsonist",
        }
    }
    pub fn team_name(self) -> &'static str {
        match self.team() {
            Team::Town => "Town",
            Team::Mafia => "Mafia",
            Team::Neutral => "Neutral",
        }
    }
    pub fn description(self) -> &'static str {
        use Role::*;
        match self {
            Mafioso => "You are part of the Mafia. Each Night, vote privately with your team on one living player to eliminate. Stay hidden during the Day.",
            Godfather => "You appear as 'Not Mafia' to the Detective. You vote with the Mafia on the Night kill and can perform the kill yourself if no Mafioso is able to.",
            Consigliere => "Each Night you investigate one living player and learn their exact role. You also vote with the Mafia on the Night kill.",
            Framer => "Each Night you choose one player who will appear as 'Mafia' to the Detective for that Night. You also vote with the Mafia on the Night kill.",
            MafiaRoleblocker => "Each Night you block one player's Night ability. Roleblocks resolve before every other action. You also vote on the Mafia's Night kill.",
            Janitor => "You vote on the Mafia's Night kill and may choose the same target to hide their role from the morning announcement. Limited uses.",
            Detective => "Each Night you investigate one living player and learn whether they appear 'Mafia' or 'Not Mafia'. Only you see the result. (The Godfather shows as Not Mafia; a framed player shows as Mafia.)",
            Doctor => "Each Night you protect one living player from being killed. If the Mafia attacks that player, the attack fails.",
            Villager => "You have no Night ability. Use the Day discussion and your vote to find the Mafia and convince the Town.",
            Vigilante => "Each Night you may shoot one living player dead. You can accidentally kill Town players. You have a limited number of shots.",
            Bodyguard => "Each Night you protect one other living player. If that player is attacked, you die instead. You cannot protect yourself.",
            Mayor => "You have no Night ability. Your vote during the Day counts as two votes.",
            Mason => "You share a secret bond with the other Masons: you know who they are. You have no Night ability.",
            Tracker => "Each Night you follow one living player and learn whom they visited, or that they visited nobody.",
            Watcher => "Each Night you watch one living player and learn which players visited them. You do not learn what actions they used.",
            TownRoleblocker => "Each Night you block one other player's Night ability. A roleblocked player fails silently and does not visit anyone.",
            Medium => "During the Night you may speak with dead Town players in a private séance, if the host enabled this feature. You have no other Night action.",
            Psychic => "Each Night you receive a truthful but vague clue about the players or their alignments. You choose no target.",
            Jester => "You win personally if you are eliminated by a Day vote. The game keeps going after your win. Act suspicious!",
            Survivor => "You win personally if you are still alive when the game ends, no matter which team wins. You have no Night ability.",
            SerialKiller => "Each Night you may kill one living player. You are alone: you win only by becoming the final living player.",
            Executioner => "You are assigned a Town target. If that target is eliminated by a Day vote, you win personally. If they die any other way, you become a Survivor.",
            Arsonist => "Each Night you may douse one living player in gasoline. Once someone is doused, you may ignite instead to kill every living doused player. You win only by becoming the final living player.",
        }
    }
    pub fn short(self) -> &'static str {
        use Role::*;
        match self {
            Mafioso => "Kill with the Mafia",
            Godfather => "Kill with the Mafia · appears innocent",
            Consigliere => "Learn exact role",
            Framer => "Frame as Mafia",
            MafiaRoleblocker => "Block a player",
            Janitor => "Hide a Mafia victim's role",
            Detective => "Investigate Mafia or not",
            Doctor => "Protect from death",
            Villager => "Talk & vote",
            Vigilante => "Shoot at Night",
            Bodyguard => "Die for your target",
            Mayor => "Vote counts twice",
            Mason => "Know your fellow Masons",
            Tracker => "See whom they visited",
            Watcher => "See who visited them",
            TownRoleblocker => "Block a player",
            Medium => "Talk to dead Town at Night",
            Psychic => "Receive a vague clue",
            Jester => "Get voted out to win",
            Survivor => "Stay alive until the end",
            SerialKiller => "Kill all alone",
            Executioner => "Get your target voted out",
            Arsonist => "Douse then ignite",
        }
    }
    pub fn is_neutral(self) -> bool {
        self.team() == Team::Neutral
    }
}

pub const ADVANCED_TOWN: [Role; 9] = [
    Role::Vigilante, Role::Bodyguard, Role::Mayor, Role::Mason, Role::Tracker, Role::Watcher, Role::TownRoleblocker, Role::Medium, Role::Psychic,
];
pub const ADVANCED_MAFIA: [Role; 5] = [Role::Godfather, Role::Consigliere, Role::Framer, Role::MafiaRoleblocker, Role::Janitor];
pub const ADVANCED_NEUTRAL: [Role; 5] = [Role::Jester, Role::Survivor, Role::SerialKiller, Role::Executioner, Role::Arsonist];

// ---------------------------------------------------------------------------
// Room configuration (host editable, public to the room)
// ---------------------------------------------------------------------------
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct RoomConfig {
    /// false = locked recommended preset by player count, true = custom Mafia count
    pub preset_custom: bool,
    pub mafia_count: u8,
    // Town advanced
    pub vigilante: bool,
    pub bodyguard: bool,
    pub mayor: bool,
    pub mason: bool,
    pub tracker: bool,
    pub watcher: bool,
    pub town_rb: bool,
    pub medium: bool,
    pub psychic: bool,
    // Mafia advanced
    pub godfather: bool,
    pub consigliere: bool,
    pub framer: bool,
    pub mafia_rb: bool,
    pub janitor: bool,
    // Neutral
    pub jester: bool,
    pub survivor: bool,
    pub serial_killer: bool,
    pub executioner: bool,
    pub arsonist: bool,
    // Advanced tuning
    pub vigilante_shots: u8,
    pub janitor_uses: u8,
    pub mason_count: u8,
    // Mafia settings
    pub discussion_secs: u16,
    pub voting_secs: u16,
    pub night_secs: u16,
    pub reveal_roles: bool,
    pub public_votes: bool,
    pub dead_chat: bool,
    pub doctor_self_protect: bool,
    pub doctor_repeat_protect: bool,
    pub mayor_public: bool,
    pub medium_enabled: bool,
    // General
    pub disconnect_secs: u16,
    // Draw & Guess
    pub draw_rounds: u8,
    pub draw_secs: u16,
    // Telephone
    pub phone_rounds: u8,
    pub phone_prompt_secs: u16,
    pub phone_draw_secs: u16,
    pub phone_describe_secs: u16,
}

impl Default for RoomConfig {
    fn default() -> Self {
        RoomConfig {
            preset_custom: false,
            mafia_count: 1,
            vigilante: false,
            bodyguard: false,
            mayor: false,
            mason: false,
            tracker: false,
            watcher: false,
            town_rb: false,
            medium: false,
            psychic: false,
            godfather: false,
            consigliere: false,
            framer: false,
            mafia_rb: false,
            janitor: false,
            jester: false,
            survivor: false,
            serial_killer: false,
            executioner: false,
            arsonist: false,
            vigilante_shots: 2,
            janitor_uses: 2,
            mason_count: 2,
            discussion_secs: 120,
            voting_secs: 45,
            night_secs: 30,
            reveal_roles: true,
            public_votes: true,
            dead_chat: true,
            doctor_self_protect: true,
            doctor_repeat_protect: false,
            mayor_public: true,
            medium_enabled: true,
            disconnect_secs: 60,
            draw_rounds: 3,
            draw_secs: 80,
            phone_rounds: 2,
            phone_prompt_secs: 30,
            phone_draw_secs: 70,
            phone_describe_secs: 30,
        }
    }
}

impl RoomConfig {
    pub fn advanced_enabled(&self, r: Role) -> bool {
        match r {
            Role::Vigilante => self.vigilante,
            Role::Bodyguard => self.bodyguard,
            Role::Mayor => self.mayor,
            Role::Mason => self.mason,
            Role::Tracker => self.tracker,
            Role::Watcher => self.watcher,
            Role::TownRoleblocker => self.town_rb,
            Role::Medium => self.medium,
            Role::Psychic => self.psychic,
            Role::Godfather => self.godfather,
            Role::Consigliere => self.consigliere,
            Role::Framer => self.framer,
            Role::MafiaRoleblocker => self.mafia_rb,
            Role::Janitor => self.janitor,
            Role::Jester => self.jester,
            Role::Survivor => self.survivor,
            Role::SerialKiller => self.serial_killer,
            Role::Executioner => self.executioner,
            Role::Arsonist => self.arsonist,
            _ => false,
        }
    }
    pub fn set_advanced(&mut self, r: Role, on: bool) {
        match r {
            Role::Vigilante => self.vigilante = on,
            Role::Bodyguard => self.bodyguard = on,
            Role::Mayor => self.mayor = on,
            Role::Mason => self.mason = on,
            Role::Tracker => self.tracker = on,
            Role::Watcher => self.watcher = on,
            Role::TownRoleblocker => self.town_rb = on,
            Role::Medium => self.medium = on,
            Role::Psychic => self.psychic = on,
            Role::Godfather => self.godfather = on,
            Role::Consigliere => self.consigliere = on,
            Role::Framer => self.framer = on,
            Role::MafiaRoleblocker => self.mafia_rb = on,
            Role::Janitor => self.janitor = on,
            Role::Jester => self.jester = on,
            Role::Survivor => self.survivor = on,
            Role::SerialKiller => self.serial_killer = on,
            Role::Executioner => self.executioner = on,
            Role::Arsonist => self.arsonist = on,
            _ => {}
        }
    }
    pub fn clamp(&mut self) {
        self.mafia_count = self.mafia_count.clamp(1, 10);
        self.vigilante_shots = self.vigilante_shots.clamp(1, 5);
        self.janitor_uses = self.janitor_uses.clamp(1, 5);
        self.mason_count = self.mason_count.clamp(2, 6);
        self.discussion_secs = self.discussion_secs.clamp(15, 600);
        self.voting_secs = self.voting_secs.clamp(10, 300);
        self.night_secs = self.night_secs.clamp(10, 180);
        self.disconnect_secs = self.disconnect_secs.clamp(15, 600);
        self.draw_rounds = self.draw_rounds.clamp(1, 8);
        self.draw_secs = self.draw_secs.clamp(30, 240);
        self.phone_rounds = self.phone_rounds.clamp(1, 4);
        self.phone_prompt_secs = self.phone_prompt_secs.clamp(10, 120);
        self.phone_draw_secs = self.phone_draw_secs.clamp(20, 180);
        self.phone_describe_secs = self.phone_describe_secs.clamp(10, 120);
    }
}

// ---------------------------------------------------------------------------
// Mafia setup calculation + validation
// ---------------------------------------------------------------------------
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct MafiaSetup {
    pub mafia: usize,
    pub detective: usize,
    pub doctor: usize,
    pub villagers: usize,
    pub advanced: Vec<(Role, usize)>,
    pub total: usize,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub summary: String,
}

pub fn preset_mafia_count(n: usize) -> usize {
    match n {
        0..=6 => 1,
        7..=9 => 2,
        10..=12 => 3,
        13..=15 => 4,
        _ => 5,
    }
}

pub fn mafia_setup(cfg: &RoomConfig, n: usize) -> MafiaSetup {
    let mut s = MafiaSetup::default();
    let mafia = if cfg.preset_custom { cfg.mafia_count as usize } else { preset_mafia_count(n) };
    s.mafia = mafia;
    s.detective = 1;
    s.doctor = 1;
    for r in ADVANCED_TOWN.iter().chain(ADVANCED_MAFIA.iter()).chain(ADVANCED_NEUTRAL.iter()) {
        if cfg.advanced_enabled(*r) {
            let c = match r {
                Role::Mason => cfg.mason_count.clamp(2, 6) as usize,
                _ => 1,
            };
            s.advanced.push((*r, c));
        }
    }
    let adv_total: usize = s.advanced.iter().map(|(_, c)| *c).sum();
    let fixed = mafia + 1 + 1 + adv_total;
    let villagers = if n >= 5 { n.saturating_sub(fixed) } else { 0 };
    s.villagers = villagers;
    s.total = mafia + 1 + 1 + adv_total + villagers;

    let mut parts: Vec<String> = Vec::new();
    parts.push(format!("{} Mafioso{}", mafia, if mafia == 1 { "" } else { "s" }));
    parts.push("1 Detective".into());
    parts.push("1 Doctor".into());
    for (r, c) in &s.advanced {
        parts.push(format!("{} {}", c, r.name()));
    }
    if villagers > 0 {
        parts.push(format!("{} Villager{}", villagers, if villagers == 1 { "" } else { "s" }));
    }
    s.summary = parts.join(", ");

    if n < MIN_MAFIA_PLAYERS {
        s.errors.push(format!("Mafia needs at least {} players (currently {}).", MIN_MAFIA_PLAYERS, n));
    } else {
        if cfg.preset_custom && cfg.mafia_count == 0 {
            s.errors.push("At least one Mafioso is required.".into());
        }
        if fixed + 1 > n {
            s.errors.push(format!(
                "Too many special roles for {} players ({} specials). Disable some roles or add players — at least 1 Villager is required.",
                n, fixed
            ));
        }
        if mafia >= n.saturating_sub(mafia) {
            s.errors.push("Mafia would already equal or outnumber everyone else at the start. Reduce the Mafia count.".into());
        }
        let has_neutral = s.advanced.iter().any(|(r, _)| r.is_neutral());
        if has_neutral && n < 8 {
            s.errors.push("Neutral roles (Jester, Survivor, Serial Killer, Executioner, Arsonist) are only allowed with 8 or more players.".into());
        }
        let killers = mafia + cfg.vigilante as usize + cfg.serial_killer as usize + cfg.arsonist as usize;
        if killers >= 3 && n < 10 {
            s.warnings.push(format!("Lots of killing roles ({}) for {} players — nights may wipe out much of the town. Consider removing one.", killers, n));
        } else if killers * 5 >= n * 2 && n < 14 {
            s.warnings.push(format!("{} killing roles in a {} player game strongly favors the killers.", killers, n));
        }
        let mason_bonus = if cfg.mason { 0.3 * cfg.mason_count.min(4) as f64 } else { 0.0 };
        let town_power = 2.0
            + cfg.vigilante as u8 as f64 * 1.2
            + cfg.bodyguard as u8 as f64
            + cfg.tracker as u8 as f64 * 0.8
            + cfg.watcher as u8 as f64 * 0.8
            + cfg.town_rb as u8 as f64 * 0.8
            + cfg.psychic as u8 as f64 * 0.5
            + cfg.mayor as u8 as f64 * 0.5
            + cfg.medium as u8 as f64 * 0.3
            + mason_bonus;
        let mafia_power = mafia as f64
            + cfg.consigliere as u8 as f64 * 0.6
            + cfg.framer as u8 as f64 * 0.5
            + cfg.mafia_rb as u8 as f64 * 0.5
            + cfg.janitor as u8 as f64 * 0.3
            + cfg.godfather as u8 as f64 * 0.3;
        if town_power > mafia_power * 2.3 + 0.6 {
            s.warnings.push("This setup strongly favors Town: there is a lot of Town power for the number of Mafia.".into());
        } else if mafia_power > town_power * 2.2 + 0.5 {
            s.warnings.push("This setup strongly favors Mafia: there are too few Town power roles for the Mafia count.".into());
        }
        if cfg.serial_killer && cfg.arsonist {
            s.warnings.push("Serial Killer and Arsonist together create two independent killers — chaotic and swingy.".into());
        }
        if cfg.vigilante && n <= 7 && (cfg.serial_killer || cfg.arsonist) {
            s.warnings.push("Vigilante plus an independent killer in a small game can make Town lose very quickly.".into());
        }
    }
    s
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------
fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
pub struct Stroke {
    pub c: u8,
    pub sz: u8,
    pub erase: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hex: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fill: bool,
    pub pts: Vec<[f32; 2]>,
}

// ---------------------------------------------------------------------------
// Per-mode views sent to clients (already filtered for one viewer)
// ---------------------------------------------------------------------------
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct LogEntry {
    pub day: u32,
    /// "night" | "day" | "vote" | "system" | "end"
    pub tag: String,
    pub text: String,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct MafiaPlayerView {
    pub id: u32,
    pub alive: bool,
    pub role: Option<Role>,
    pub role_note: Option<String>,
    pub is_teammate: bool,
    pub revealed: bool,
    pub mayor: bool,
    /// Full vote is public: Some(Some(target)) or Some(None) for skip. Hidden while voting: None.
    pub voted_for: Option<Option<u32>>,
    /// Weighted votes received (filled when public or voting ended).
    pub votes: Option<u32>,
    pub voters: Option<Vec<u32>>,
    pub has_won_personal: Option<String>,
    pub doused: Option<bool>,
    pub is_exec_target: bool,
    pub disconnected: bool,
    pub inactive: bool,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct MafiaView {
    pub day: u32,
    /// "night" | "discussion" | "voting" | "ended"
    pub phase: String,
    pub remaining_ms: i64,
    pub phase_ms: i64,
    // --- private to the viewer ---
    pub role: Role,
    pub team: String,
    pub role_desc: String,
    pub role_short: String,
    pub alive: bool,
    pub teammates: Vec<u32>,
    pub mafia_roster: Vec<(u32, Role)>,
    pub team_label: String,
    pub notes: Vec<String>,
    pub shots_left: u8,
    pub janitor_left: u8,
    pub executioner_target: Option<u32>,
    pub personal_win: Option<String>,
    pub your_night_target: Option<u32>,
    pub your_mafia_vote: Option<u32>,
    pub your_ignite: bool,
    pub your_vote: Option<Option<u32>>,
    // --- action info ---
    pub can_act: bool,
    pub can_side_chat_dead: bool,
    pub can_side_chat_seance: bool,
    pub can_side_chat_mafia: bool,
    pub action_kind: String,
    pub action_prompt: String,
    pub allow_no_action: bool,
    pub can_ignite: bool,
    pub allowed_targets: Vec<u32>,
    pub allowed_mafia_targets: Vec<u32>,
    pub can_mafia_vote: bool,
    pub can_skip_vote: bool,
    pub voting_allowed: Vec<u32>,
    pub can_skip_discussion: bool,
    // --- public board ---
    pub players: Vec<MafiaPlayerView>,
    pub log: Vec<LogEntry>,
    pub chat: Vec<ChatMsg>,
    pub dead_chat: Vec<ChatMsg>,
    pub seance_chat: Vec<ChatMsg>,
    pub mafia_chat: Vec<ChatMsg>,
    pub voted_ids: Vec<u32>,
    pub living_count: u32,
    pub tallies: Vec<(Option<u32>, u32)>,
    pub morning_report: Vec<String>,
    pub vote_report: Option<String>,
    pub reveal_roles: bool,
    pub public_votes: bool,
    pub dead_chat_enabled: bool,
    pub medium_enabled: bool,
    pub paused: Option<String>,
    pub chat_allowed: bool,
    pub finished: bool,
    pub winner: Option<String>,
    pub winner_label: Option<String>,
    pub personal_wins: Vec<(u32, String)>,
    pub phase_seq: u32,
    pub host_id: u32,
    pub total_days: u32,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct DrawView {
    /// "choosing" | "drawing" | "round_end" | "ended"
    pub phase: String,
    pub round: u8,
    pub total_rounds: u8,
    pub turn: u16,
    pub total_turns: u16,
    pub drawer: Option<u32>,
    pub drawer_name: String,
    pub word_hint: String,
    pub word_len: u32,
    pub word: Option<String>,
    pub choices: Vec<String>,
    pub remaining_ms: i64,
    pub phase_ms: i64,
    pub scores: Vec<(u32, u32)>,
    pub round_gains: Vec<(u32, i32)>,
    pub guessed: Vec<u32>,
    pub you_guessed: bool,
    pub you_are_drawer: bool,
    pub can_draw: bool,
    pub can_choose: bool,
    pub can_guess: bool,
    pub strokes: Vec<Stroke>,
    pub stroke_seq: u64,
    pub chat: Vec<ChatMsg>,
    pub paused: Option<String>,
    pub phase_seq: u32,
    pub last_word: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct PhoneItem {
    pub author: u32,
    /// "prompt" | "draw" | "describe"
    pub kind: String,
    pub text: String,
    pub strokes: Vec<Stroke>,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct PhoneChain {
    pub starter: u32,
    pub items: Vec<PhoneItem>,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct PhoneView {
    /// "prompt" | "draw" | "describe" | "reveal" | "ended"
    pub phase: String,
    pub cycle: u8,
    pub rounds: u8,
    pub step: u8,
    pub total_steps: u8,
    pub remaining_ms: i64,
    pub step_ms: i64,
    pub submitted: Vec<u32>,
    pub you_submitted: bool,
    pub prompt_text: Option<String>,
    pub received_drawing: Option<Vec<Stroke>>,
    pub your_submission_text: Option<String>,
    pub chains: Vec<PhoneChain>,
    pub reveal_index: usize,
    pub paused: Option<String>,
    pub phase_seq: u32,
}

// ---------------------------------------------------------------------------
// Wire protocol
// ---------------------------------------------------------------------------
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum C2S {
    Hello { name: String, avatar: Avatar, code: Option<String>, create: bool, resume: Option<String> },
    Chat { text: String },
    SideChat { channel: String, text: String },
    Ready,
    Leave,
    SetMode { mode: String },
    Start { override_ready: bool },
    Config { cfg: RoomConfig },
    AddBot,
    RemoveBot { id: u32 },
    Kick { id: u32 },
    SkipDiscussion,
    NightAction { target: Option<u32>, value: Option<String> },
    MafiaVote { target: Option<u32> },
    DayVote { target: Option<u32> },
    ChooseWord { index: u8 },
    Stroke { stroke: Stroke },
    UndoStroke,
    RedoStroke,
    ClearCanvas,
    PhoneText { text: String },
    PhoneDone,
    RevealStep { delta: i32 },
    RevealFinish,
    Pause { paused: bool },
    PlayAgain,
    Ping,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum S2C {
    Welcome { you: u32, token: String, code: String, host_addr: String },
    Snapshot { snap: Box<Snapshot> },
    Error { msg: String },
    Pong,
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Snapshot {
    pub code: String,
    pub you: u32,
    pub host: u32,
    pub players: Vec<PlayerView>,
    pub mode: String,
    pub in_game: Option<String>,
    pub chat: Vec<ChatMsg>,
    pub cfg: RoomConfig,
    pub mafia: Option<MafiaView>,
    pub draw: Option<DrawView>,
    pub phone: Option<PhoneView>,
    pub notice: Option<String>,
    pub paused: Option<String>,
    pub invite_code: String,
    pub phase_seq: u32,
    pub ready_count: u32,
    pub player_count: u32,
    pub mafia_setup: MafiaSetup,
    pub server_time_ms: u64,
    pub phase_ends_at_ms: Option<i64>,
    pub draw_min_players: u32,
}
