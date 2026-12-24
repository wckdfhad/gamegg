// Exact C2S / S2C JSON protocol matching app/src/model.rs

export const MAX_PLAYERS = 20;
export const MIN_MAFIA_PLAYERS = 5;
export const MIN_DRAW_PLAYERS = 2;

export interface Avatar {
  color: number;
  body: number;
  hat: number;
}

export const AVATAR_COLORS = [
  '#7C5CFF',
  '#22D3EE',
  '#3DDC97',
  '#FFC857',
  '#FF7A59',
  '#FF5D8F',
  '#5B8CFF',
  '#B388FF',
] as const;

export const AVATAR_BODIES = ['Round', 'Tall', 'Star', 'Cat'] as const;
export const AVATAR_HATS = ['None', 'Cap', 'Top hat', 'Crown', 'Halo', 'Beanie'] as const;
export const DRAW_PALETTE = [
  '#1B1D2A',
  '#E5484D',
  '#F5A524',
  '#30A46C',
  '#3E8BFF',
  '#8E4EC6',
  '#FFFFFF',
  '#8B5E3C',
  '#FF5D8F',
  '#22D3EE',
  '#A3E635',
  '#6E7391',
] as const;

export interface PlayerView {
  id: number;
  name: string;
  avatar: Avatar;
  ready: boolean;
  connected: boolean;
  is_host: boolean;
  is_bot: boolean;
  inactive: boolean;
}

export interface ChatMsg {
  from: number | null;
  name: string;
  text: string;
  kind: string; // "chat" | "system" | "correct" | "close" | "reveal" | "guessed_chat"
  channel: string; // "party" | "public" | "dead" | "seance" | "mafia"
}

export type Role =
  | 'mafioso'
  | 'godfather'
  | 'consigliere'
  | 'framer'
  | 'mafia_roleblocker'
  | 'janitor'
  | 'detective'
  | 'doctor'
  | 'villager'
  | 'vigilante'
  | 'bodyguard'
  | 'mayor'
  | 'mason'
  | 'tracker'
  | 'watcher'
  | 'town_roleblocker'
  | 'medium'
  | 'psychic'
  | 'jester'
  | 'survivor'
  | 'serial_killer'
  | 'executioner'
  | 'arsonist';

export const ADVANCED_TOWN: Role[] = [
  'vigilante',
  'bodyguard',
  'mayor',
  'mason',
  'tracker',
  'watcher',
  'town_roleblocker',
  'medium',
  'psychic',
];

export const ADVANCED_MAFIA: Role[] = [
  'godfather',
  'consigliere',
  'framer',
  'mafia_roleblocker',
  'janitor',
];

export const ADVANCED_NEUTRAL: Role[] = [
  'jester',
  'survivor',
  'serial_killer',
  'executioner',
  'arsonist',
];

export interface RoleMeta {
  name: string;
  team: 'Town' | 'Mafia' | 'Neutral';
  short: string;
  configKey?: keyof RoomConfig;
}

export const ROLE_META: Record<Role, RoleMeta> = {
  mafioso: { name: 'Mafioso', team: 'Mafia', short: 'Kill with the Mafia' },
  godfather: { name: 'Godfather', team: 'Mafia', short: 'Kill with the Mafia · appears innocent', configKey: 'godfather' },
  consigliere: { name: 'Consigliere', team: 'Mafia', short: 'Learn exact role', configKey: 'consigliere' },
  framer: { name: 'Framer', team: 'Mafia', short: 'Frame as Mafia', configKey: 'framer' },
  mafia_roleblocker: { name: 'Mafia Roleblocker', team: 'Mafia', short: 'Block a player', configKey: 'mafia_rb' },
  janitor: { name: 'Janitor', team: 'Mafia', short: "Hide a Mafia victim's role", configKey: 'janitor' },
  detective: { name: 'Detective', team: 'Town', short: 'Investigate Mafia or not' },
  doctor: { name: 'Doctor', team: 'Town', short: 'Protect from death' },
  villager: { name: 'Villager', team: 'Town', short: 'Talk & vote' },
  vigilante: { name: 'Vigilante', team: 'Town', short: 'Shoot at Night', configKey: 'vigilante' },
  bodyguard: { name: 'Bodyguard', team: 'Town', short: 'Die for your target', configKey: 'bodyguard' },
  mayor: { name: 'Mayor', team: 'Town', short: 'Vote counts twice', configKey: 'mayor' },
  mason: { name: 'Mason', team: 'Town', short: 'Know your fellow Masons', configKey: 'mason' },
  tracker: { name: 'Tracker', team: 'Town', short: 'See whom they visited', configKey: 'tracker' },
  watcher: { name: 'Watcher', team: 'Town', short: 'See who visited them', configKey: 'watcher' },
  town_roleblocker: { name: 'Town Roleblocker', team: 'Town', short: 'Block a player', configKey: 'town_rb' },
  medium: { name: 'Medium', team: 'Town', short: 'Talk to dead Town at Night', configKey: 'medium' },
  psychic: { name: 'Psychic', team: 'Town', short: 'Receive a vague clue', configKey: 'psychic' },
  jester: { name: 'Jester', team: 'Neutral', short: 'Get voted out to win', configKey: 'jester' },
  survivor: { name: 'Survivor', team: 'Neutral', short: 'Stay alive until the end', configKey: 'survivor' },
  serial_killer: { name: 'Serial Killer', team: 'Neutral', short: 'Kill all alone', configKey: 'serial_killer' },
  executioner: { name: 'Executioner', team: 'Neutral', short: 'Get your target voted out', configKey: 'executioner' },
  arsonist: { name: 'Arsonist', team: 'Neutral', short: 'Douse then ignite', configKey: 'arsonist' },
};

export interface RoomConfig {
  preset_custom: boolean;
  mafia_count: number;
  vigilante: boolean;
  bodyguard: boolean;
  mayor: boolean;
  mason: boolean;
  tracker: boolean;
  watcher: boolean;
  town_rb: boolean;
  medium: boolean;
  psychic: boolean;
  godfather: boolean;
  consigliere: boolean;
  framer: boolean;
  mafia_rb: boolean;
  janitor: boolean;
  jester: boolean;
  survivor: boolean;
  serial_killer: boolean;
  executioner: boolean;
  arsonist: boolean;
  vigilante_shots: number;
  janitor_uses: number;
  mason_count: number;
  discussion_secs: number;
  voting_secs: number;
  night_secs: number;
  reveal_roles: boolean;
  public_votes: boolean;
  dead_chat: boolean;
  doctor_self_protect: boolean;
  doctor_repeat_protect: boolean;
  mayor_public: boolean;
  medium_enabled: boolean;
  disconnect_secs: number;
  draw_rounds: number;
  draw_secs: number;
  phone_rounds: number;
  phone_prompt_secs: number;
  phone_draw_secs: number;
  phone_describe_secs: number;
}

export function defaultRoomConfig(): RoomConfig {
  return {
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
  };
}

export interface MafiaSetup {
  mafia: number;
  detective: number;
  doctor: number;
  villagers: number;
  advanced: [Role, number][];
  total: number;
  errors: string[];
  warnings: string[];
  summary: string;
}

export function presetMafiaCount(n: number): number {
  if (n <= 6) return 1;
  if (n <= 9) return 2;
  if (n <= 12) return 3;
  if (n <= 15) return 4;
  return 5;
}

export function computeMafiaSetup(cfg: RoomConfig, n: number): MafiaSetup {
  const mafia = cfg.preset_custom ? cfg.mafia_count : presetMafiaCount(n);
  const advanced: [Role, number][] = [];
  for (const r of [...ADVANCED_TOWN, ...ADVANCED_MAFIA, ...ADVANCED_NEUTRAL]) {
    const key = ROLE_META[r].configKey;
    if (key && cfg[key]) {
      const c = r === 'mason' ? Math.max(2, Math.min(6, cfg.mason_count)) : 1;
      advanced.push([r, c]);
    }
  }
  const advTotal = advanced.reduce((acc, [, c]) => acc + c, 0);
  const fixed = mafia + 1 + 1 + advTotal;
  const villagers = n >= 5 ? Math.max(0, n - fixed) : 0;
  const total = mafia + 1 + 1 + advTotal + villagers;

  const parts: string[] = [
    `${mafia} Mafioso${mafia === 1 ? '' : 's'}`,
    '1 Detective',
    '1 Doctor',
    ...advanced.map(([r, c]) => `${c} ${ROLE_META[r].name}`),
  ];
  if (villagers > 0) {
    parts.push(`${villagers} Villager${villagers === 1 ? '' : 's'}`);
  }
  const summary = parts.join(', ');
  const errors: string[] = [];
  const warnings: string[] = [];

  if (n < MIN_MAFIA_PLAYERS) {
    errors.push(`Mafia needs at least ${MIN_MAFIA_PLAYERS} players (currently ${n}).`);
  } else {
    if (cfg.preset_custom && cfg.mafia_count === 0) {
      errors.push('At least one Mafioso is required.');
    }
    if (fixed + 1 > n) {
      errors.push(
        `Too many special roles for ${n} players (${fixed} specials). Disable some roles or add players — at least 1 Villager is required.`
      );
    }
    if (mafia >= Math.max(0, n - mafia)) {
      errors.push('Mafia would already equal or outnumber everyone else at the start. Reduce the Mafia count.');
    }
    const hasNeutral = advanced.some(([r]) => ROLE_META[r].team === 'Neutral');
    if (hasNeutral && n < 8) {
      errors.push('Neutral roles (Jester, Survivor, Serial Killer, Executioner, Arsonist) are only allowed with 8 or more players.');
    }
    const killers = mafia + (cfg.vigilante ? 1 : 0) + (cfg.serial_killer ? 1 : 0) + (cfg.arsonist ? 1 : 0);
    if (killers >= 3 && n < 10) {
      warnings.push(`Lots of killing roles (${killers}) for ${n} players — nights may wipe out much of the town.`);
    } else if (killers * 5 >= n * 2 && n < 14) {
      warnings.push(`${killers} killing roles in a ${n} player game strongly favors the killers.`);
    }
    if (cfg.serial_killer && cfg.arsonist) {
      warnings.push('Serial Killer and Arsonist together create two independent killers — chaotic and swingy.');
    }
  }

  return { mafia, detective: 1, doctor: 1, villagers, advanced, total, errors, warnings, summary };
}

export interface Stroke {
  c: number;
  sz: number;
  erase: boolean;
  hex?: string;
  fill?: boolean;
  pts: [number, number][];
}

export interface LogEntry {
  day: number;
  tag: string;
  text: string;
}

export interface MafiaPlayerView {
  id: number;
  alive: boolean;
  role: Role | null;
  role_note: string | null;
  is_teammate: boolean;
  revealed: boolean;
  mayor: boolean;
  voted_for: (number | null) | null;
  votes: number | null;
  voters: number[] | null;
  has_won_personal: string | null;
  doused: boolean | null;
  is_exec_target: boolean;
  disconnected: boolean;
  inactive: boolean;
}

export interface MafiaView {
  day: number;
  phase: 'night' | 'discussion' | 'voting' | 'ended' | string;
  remaining_ms: number;
  phase_ms: number;
  role: Role;
  team: string;
  role_desc: string;
  role_short: string;
  alive: boolean;
  teammates: number[];
  mafia_roster: [number, Role][];
  team_label: string;
  notes: string[];
  shots_left: number;
  janitor_left: number;
  executioner_target: number | null;
  personal_win: string | null;
  your_night_target: number | null;
  your_mafia_vote: number | null;
  your_ignite: boolean;
  your_vote: (number | null) | null;
  can_act: boolean;
  can_side_chat_dead: boolean;
  can_side_chat_seance: boolean;
  can_side_chat_mafia: boolean;
  action_kind: string;
  action_prompt: string;
  allow_no_action: boolean;
  can_ignite: boolean;
  allowed_targets: number[];
  allowed_mafia_targets: number[];
  can_mafia_vote: boolean;
  can_skip_vote: boolean;
  voting_allowed: number[];
  can_skip_discussion: boolean;
  players: MafiaPlayerView[];
  log: LogEntry[];
  chat: ChatMsg[];
  dead_chat: ChatMsg[];
  seance_chat: ChatMsg[];
  mafia_chat: ChatMsg[];
  voted_ids: number[];
  living_count: number;
  tallies: [number | null, number][];
  morning_report: string[];
  vote_report: string | null;
  reveal_roles: boolean;
  public_votes: boolean;
  dead_chat_enabled: boolean;
  medium_enabled: boolean;
  paused: string | null;
  chat_allowed: boolean;
  finished: boolean;
  winner: string | null;
  winner_label: string | null;
  personal_wins: [number, string][];
  phase_seq: number;
  host_id: number;
  total_days: number;
}

export interface DrawView {
  phase: 'choosing' | 'drawing' | 'round_end' | 'ended' | string;
  round: number;
  total_rounds: number;
  turn: number;
  total_turns: number;
  drawer: number | null;
  drawer_name: string;
  word_hint: string;
  word_len: number;
  word: string | null;
  choices: string[];
  remaining_ms: number;
  phase_ms: number;
  scores: [number, number][];
  round_gains: [number, number][];
  guessed: number[];
  you_guessed: boolean;
  you_are_drawer: boolean;
  can_draw: boolean;
  can_choose: boolean;
  can_guess: boolean;
  strokes: Stroke[];
  stroke_seq: number;
  chat: ChatMsg[];
  paused: string | null;
  phase_seq: number;
  last_word: string | null;
}

export interface PhoneItem {
  author: number;
  kind: 'prompt' | 'draw' | 'describe' | string;
  text: string;
  strokes: Stroke[];
}

export interface PhoneChain {
  starter: number;
  items: PhoneItem[];
}

export interface PhoneView {
  phase: 'prompt' | 'draw' | 'describe' | 'reveal' | 'ended' | string;
  cycle: number;
  rounds: number;
  step: number;
  total_steps: number;
  remaining_ms: number;
  step_ms: number;
  submitted: number[];
  you_submitted: boolean;
  prompt_text: string | null;
  received_drawing: Stroke[] | null;
  your_submission_text: string | null;
  chains: PhoneChain[];
  reveal_index: number;
  paused: string | null;
  phase_seq: number;
}

export interface Snapshot {
  code: string;
  you: number;
  host: number;
  players: PlayerView[];
  mode: 'mafia' | 'draw' | 'phone' | string;
  in_game: string | null;
  chat: ChatMsg[];
  cfg: RoomConfig;
  mafia: MafiaView | null;
  draw: DrawView | null;
  phone: PhoneView | null;
  notice: string | null;
  paused: string | null;
  invite_code: string;
  phase_seq: number;
  ready_count: number;
  player_count: number;
  mafia_setup: MafiaSetup;
  server_time_ms: number;
  phase_ends_at_ms?: number | null;
  draw_min_players: number;
}

export type C2S =
  | { t: 'hello'; name: string; avatar: Avatar; code: string | null; create: boolean; resume: string | null }
  | { t: 'chat'; text: string }
  | { t: 'side_chat'; channel: string; text: string }
  | { t: 'ready' }
  | { t: 'leave' }
  | { t: 'set_mode'; mode: string }
  | { t: 'start'; override_ready: boolean }
  | { t: 'config'; cfg: RoomConfig }
  | { t: 'add_bot' }
  | { t: 'remove_bot'; id: number }
  | { t: 'kick'; id: number }
  | { t: 'skip_discussion' }
  | { t: 'night_action'; target: number | null; value: string | null }
  | { t: 'mafia_vote'; target: number | null }
  | { t: 'day_vote'; target: number | null }
  | { t: 'choose_word'; index: number }
  | { t: 'stroke'; stroke: Stroke }
  | { t: 'undo_stroke' }
  | { t: 'redo_stroke' }
  | { t: 'clear_canvas' }
  | { t: 'phone_text'; text: string }
  | { t: 'phone_done' }
  | { t: 'reveal_step'; delta: number }
  | { t: 'reveal_finish' }
  | { t: 'pause'; paused: boolean }
  | { t: 'play_again' }
  | { t: 'ping' };

export type S2C =
  | { t: 'welcome'; you: number; token: string; code: string; host_addr: string }
  | { t: 'snapshot'; snap: Snapshot }
  | { t: 'error'; msg: string }
  | { t: 'pong' };
