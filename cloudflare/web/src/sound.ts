import type { ChatMsg, Snapshot } from './protocol';

export type SoundName =
  | 'chat'
  | 'click'
  | 'close'
  | 'correct'
  | 'day'
  | 'eliminate'
  | 'game_start'
  | 'join'
  | 'leave'
  | 'night'
  | 'reveal'
  | 'step'
  | 'tick'
  | 'time_up'
  | 'vote'
  | 'win'
  | 'your_turn';

const ALL_SOUNDS: SoundName[] = [
  'chat', 'click', 'close', 'correct', 'day', 'eliminate', 'game_start',
  'join', 'leave', 'night', 'reveal', 'step', 'tick', 'time_up', 'vote', 'win', 'your_turn',
];

const MUTE_KEY = 'gamegg_muted_v1';
let muted = (() => {
  try {
    return localStorage.getItem(MUTE_KEY) === '1';
  } catch {
    return false;
  }
})();

let audioCtx: AudioContext | null = null;
const buffers = new Map<SoundName, AudioBuffer>();
const inflight = new Map<SoundName, Promise<AudioBuffer | null>>();
let preloaded = false;

function getCtx(): AudioContext | null {
  if (audioCtx) return audioCtx;
  const Ctor = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!Ctor) return null;
  audioCtx = new Ctor();
  return audioCtx;
}

async function loadSound(name: SoundName): Promise<AudioBuffer | null> {
  const existing = buffers.get(name);
  if (existing) return existing;
  const pending = inflight.get(name);
  if (pending) return pending;

  const ctx = getCtx();
  if (!ctx) return null;

  const p = fetch(`/sounds/${name}.wav`)
    .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject()))
    .then((arr) => ctx.decodeAudioData(arr))
    .then((decoded) => {
      buffers.set(name, decoded);
      return decoded;
    })
    .catch(() => null)
    .finally(() => inflight.delete(name));

  inflight.set(name, p);
  return p;
}

function preloadAll(): void {
  if (preloaded) return;
  preloaded = true;
  for (const name of ALL_SOUNDS) {
    void loadSound(name);
  }
}

function unlockAudio(): void {
  const ctx = getCtx();
  if (ctx && ctx.state === 'suspended') {
    void ctx.resume().catch(() => {});
  }
  preloadAll();
}

if (typeof window !== 'undefined') {
  window.addEventListener('pointerdown', unlockAudio, { passive: true, capture: true });
  window.addEventListener('keydown', unlockAudio, { passive: true, capture: true });
}

export function isMuted(): boolean {
  return muted;
}

export function toggleMute(): boolean {
  muted = !muted;
  try {
    localStorage.setItem(MUTE_KEY, muted ? '1' : '0');
  } catch {
    // ignore
  }
  return muted;
}

function triggerBuffer(ctx: AudioContext, buf: AudioBuffer, volume: number): void {
  const src = ctx.createBufferSource();
  src.buffer = buf;
  const gain = ctx.createGain();
  gain.gain.value = Math.max(0, Math.min(1, volume));
  src.connect(gain);
  gain.connect(ctx.destination);
  src.start(0);
}

export function playSound(name: SoundName, volume = 0.7): void {
  if (muted) return;
  const ctx = getCtx();
  if (!ctx) return;
  if (ctx.state === 'suspended') {
    void ctx.resume().catch(() => {});
  }
  const buf = buffers.get(name);
  if (buf) {
    triggerBuffer(ctx, buf, volume);
  } else {
    void loadSound(name).then((loaded) => {
      if (loaded && !muted) triggerBuffer(ctx, loaded, volume);
    });
  }
}

function newestNewMsg(prev: ChatMsg[], next: ChatMsg[]): ChatMsg | null {
  if (next.length <= prev.length) return null;
  return next[next.length - 1] ?? null;
}

export function syncSounds(prev: Snapshot | null, next: Snapshot, you: number): void {
  if (!prev) return;

  if (next.players.length > prev.players.length) {
    playSound('join', 0.6);
  } else if (next.players.length < prev.players.length) {
    playSound('leave', 0.55);
  }

  if (!prev.in_game && next.in_game) {
    playSound('game_start', 0.75);
  }

  // Draw & Guess
  if (next.in_game === 'draw' && next.draw) {
    const dv = next.draw;
    const pdv = prev.draw;
    const phaseChanged = !pdv || pdv.phase !== dv.phase || pdv.phase_seq !== dv.phase_seq;
    if (phaseChanged) {
      if ((dv.phase === 'choosing' || dv.phase === 'drawing') && dv.drawer === you) {
        playSound('your_turn', 0.75);
      } else if (dv.phase === 'round_end') {
        playSound('time_up', 0.65);
      } else if (dv.phase === 'ended') {
        playSound('win', 0.8);
      }
    }
    const msg = newestNewMsg(pdv?.chat ?? [], dv.chat);
    if (msg) {
      if (msg.kind === 'correct') playSound('correct', 0.8);
      else if (msg.kind === 'close') playSound('close', 0.65);
      else if (msg.from !== null && msg.from !== you) playSound('chat', 0.5);
    } else if (pdv && dv.guessed.length > pdv.guessed.length) {
      playSound('correct', 0.8);
    }
    return;
  }

  // Mafia
  if (next.in_game === 'mafia' && next.mafia) {
    const mv = next.mafia;
    const pmv = prev.mafia;
    if (!pmv?.finished && mv.finished) {
      playSound('win', 0.8);
    } else if (!pmv || pmv.phase !== mv.phase || pmv.phase_seq !== mv.phase_seq) {
      if (mv.phase === 'night') playSound('night', 0.7);
      else if (mv.phase === 'discussion') playSound('day', 0.7);
      else if (mv.phase === 'voting') playSound('vote', 0.75);
    }
    if (pmv && mv.living_count < pmv.living_count) {
      playSound('eliminate', 0.8);
    }
    const chatPairs: [ChatMsg[], ChatMsg[]][] = [
      [pmv?.chat ?? [], mv.chat],
      [pmv?.mafia_chat ?? [], mv.mafia_chat],
      [pmv?.dead_chat ?? [], mv.dead_chat],
      [pmv?.seance_chat ?? [], mv.seance_chat],
    ];
    for (const [pList, nList] of chatPairs) {
      const msg = newestNewMsg(pList, nList);
      if (msg && msg.from !== null && msg.from !== you) {
        playSound('chat', 0.5);
        break;
      }
    }
    return;
  }

  // Telephone
  if (next.in_game === 'phone' && next.phone) {
    const pv = next.phone;
    const ppv = prev.phone;
    if (pv.phase === 'ended' && ppv?.phase !== 'ended') {
      playSound('win', 0.8);
    } else if (pv.phase === 'reveal' && (ppv?.phase !== 'reveal' || ppv?.reveal_index !== pv.reveal_index)) {
      playSound('reveal', 0.65);
    } else if (pv.phase === 'step' && (!ppv || ppv.phase_seq !== pv.phase_seq)) {
      playSound('step', 0.7);
    }
    return;
  }

  // Lobby chat
  if (!next.in_game) {
    const msg = newestNewMsg(prev.chat, next.chat);
    if (msg && msg.from !== null && msg.from !== you) {
      playSound('chat', 0.5);
    }
  }
}
