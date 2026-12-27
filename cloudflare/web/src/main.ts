import './styles.css';
import type { DrawToolState, InteractiveCanvasHandle } from './canvas';
import { renderChatMessagesHtml, scrollChatToBottom } from './components/chat';
import { renderRoomModalsHtml, type RoomModalKind } from './components/modals';
import {
  buildInviteUrl,
  clearSession,
  GameNet,
  loadSavedProfile,
  loadSavedSession,
  parseJoinCodeFromUrl,
  saveProfile,
  saveSession,
  type SavedSession,
} from './net';
import type { Avatar, C2S, S2C, Snapshot, Stroke } from './protocol';
import { renderDrawScreen } from './screens/draw';
import { renderLobbyScreen, type MobileTab } from './screens/lobby';
import { renderMafiaScreen, type MafiaUiContext } from './screens/mafia';
import { renderPhoneScreen } from './screens/phone';
import { renderWelcomeScreen } from './screens/welcome';
import { playSound, syncSounds, toggleMute } from './sound';
import { PhaseTimer } from './timer';
import { fmtTime, shareOrCopyInvite } from './utils';

const appRoot = document.getElementById('app')!;

// Create toast container outside #app so re-renders don't wipe toasts
const toastHost = document.createElement('div');
toastHost.className = 'toast-host';
document.body.appendChild(toastHost);

const modalRoot = document.createElement('div');
modalRoot.id = 'modal-root';
document.body.appendChild(modalRoot);

function showToast(msg: string, tone: 'good' | 'warn' | 'bad' = 'good'): void {
  const el = document.createElement('div');
  el.className = `toast toast-${tone}`;
  el.textContent = msg;
  toastHost.appendChild(el);
  window.setTimeout(() => {
    el.classList.add('is-leaving');
    window.setTimeout(() => el.remove(), 250);
  }, 3200);
}

// Keyboard-safe viewport height for mobile browsers
function syncVisualViewport(): void {
  const vv = window.visualViewport;
  const h = vv ? vv.height : window.innerHeight;
  document.documentElement.style.setProperty('--vvh', `${Math.round(h)}px`);
}
syncVisualViewport();
window.visualViewport?.addEventListener('resize', syncVisualViewport);
window.addEventListener('resize', syncVisualViewport);

const profile = loadSavedProfile();
const urlJoinCode = parseJoinCodeFromUrl();

interface AppState {
  name: string;
  avatar: Avatar;
  joinCode: string;
  connectingLabel: string | null;
  notice: string | null;
  savedSession: SavedSession | null;
  snap: Snapshot | null;
  you: number;
  mobileTab: MobileTab;
  drawerOpen: boolean;
  unreadChat: number;
  lastChatCount: number;
  lastChatScope: string;
  mafiaSideTab: MafiaUiContext['sideTab'];
  drawTool: DrawToolState;
  drawLastSeq: number;
  phoneLocalStrokes: Stroke[];
  phoneRedoStack: Stroke[];
  phoneTextDraft: string;
  phoneLastKey: string;
  modalOpen: RoomModalKind;
}

const state: AppState = {
  name: profile.name,
  avatar: profile.avatar,
  joinCode: urlJoinCode ?? '',
  connectingLabel: null,
  notice: null,
  savedSession: loadSavedSession(),
  snap: null,
  you: 0,
  mobileTab: 'game',
  drawerOpen: false,
  unreadChat: 0,
  lastChatCount: 0,
  lastChatScope: '',
  mafiaSideTab: 'public',
  drawTool: { color: 0, size: 1, eraser: false, bucket: false, customHex: null },
  drawLastSeq: -1,
  phoneLocalStrokes: [],
  phoneRedoStack: [],
  phoneTextDraft: '',
  phoneLastKey: '',
  modalOpen: null,
};

const timer = new PhaseTimer();
let cleanupCurrentScreen: (() => void) | null = null;
let activeDraw: { key: string; handle: InteractiveCanvasHandle } | null = null;
let manualLeave = false;
let reconnectTimer: number | null = null;
let reconnectAttempt = 0;

function clearReconnectTimer(): void {
  if (reconnectTimer !== null) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
}

function scheduleAutoReconnect(): void {
  if (manualLeave || !state.savedSession || reconnectTimer !== null) return;
  const delay = Math.min(5000, 800 * Math.pow(1.6, reconnectAttempt));
  reconnectAttempt++;
  reconnectTimer = window.setTimeout(() => {
    reconnectTimer = null;
    if (!manualLeave && state.savedSession && !net.isConnected()) {
      connectResume();
    }
  }, delay);
}

const net = new GameNet({
  onStatus(status, label) {
    if (status === 'connecting') {
      if (!state.snap) {
        state.connectingLabel = label ?? 'Connecting…';
        render();
      }
    } else if (status === 'connected') {
      state.connectingLabel = null;
      reconnectAttempt = 0;
      clearReconnectTimer();
    }
  },
  onMessage(msg: S2C) {
    if (msg.t === 'welcome') {
      state.you = msg.you;
      state.notice = null;
      const saved: SavedSession = {
        code: msg.code,
        token: msg.token,
        name: state.name.trim() || 'Player',
        avatar: state.avatar,
      };
      state.savedSession = saved;
      saveSession(saved);
      saveProfile(saved.name, saved.avatar);
      // Update URL cleanly to /join/CODE if not already there
      const desiredPath = `/join/${msg.code}`;
      if (window.location.pathname !== desiredPath) {
        window.history.replaceState(null, '', desiredPath);
      }
    } else if (msg.t === 'snapshot') {
      const prevSnap = state.snap;
      const prevMode = state.snap?.in_game;
      state.snap = msg.snap;
      state.you = msg.snap.you;
      syncSounds(prevSnap, msg.snap, msg.snap.you);

      // Sync timer
      if (msg.snap.mafia) {
        const mv = msg.snap.mafia;
        timer.sync(
          `mafia:${mv.phase}:${mv.phase_seq}`,
          mv.remaining_ms,
          mv.phase_ms,
          mv.paused != null,
          msg.snap.server_time_ms,
          msg.snap.phase_ends_at_ms
        );
      } else if (msg.snap.draw) {
        const dv = msg.snap.draw;
        if (state.drawLastSeq !== dv.phase_seq) {
          state.drawLastSeq = dv.phase_seq;
          state.drawTool = { color: 0, size: 1, eraser: false, bucket: false, customHex: null };
        }
        timer.sync(
          `draw:${dv.phase}:${dv.phase_seq}`,
          dv.remaining_ms,
          dv.phase_ms,
          dv.paused != null,
          msg.snap.server_time_ms,
          msg.snap.phase_ends_at_ms
        );
      } else if (msg.snap.phone) {
        const pv = msg.snap.phone;
        const pKey = `${pv.phase}:${pv.phase_seq}:${pv.reveal_index}`;
        if (state.phoneLastKey !== pKey) {
          state.phoneLastKey = pKey;
          state.drawTool = { color: 0, size: 1, eraser: false, bucket: false, customHex: null };
          state.phoneLocalStrokes = [];
          state.phoneRedoStack = [];
          if (pv.phase === 'prompt') {
            state.phoneTextDraft = pv.your_submission_text ?? pv.prompt_text ?? '';
          } else if (pv.phase === 'describe') {
            state.phoneTextDraft = pv.your_submission_text ?? '';
          } else {
            state.phoneTextDraft = '';
          }
        }
        timer.sync(
          `phone:${pv.phase}:${pv.phase_seq}`,
          pv.remaining_ms,
          pv.step_ms,
          pv.paused != null,
          msg.snap.server_time_ms,
          msg.snap.phase_ends_at_ms
        );
      }

      if (prevMode !== msg.snap.in_game) {
        state.mobileTab = 'game';
        state.drawerOpen = false;
      }

      const scope = msg.snap.in_game ?? 'lobby';
      const chatCount =
        scope === 'mafia' && msg.snap.mafia
          ? msg.snap.mafia.chat.length +
            msg.snap.mafia.mafia_chat.length +
            msg.snap.mafia.dead_chat.length +
            msg.snap.mafia.seance_chat.length
          : scope === 'draw' && msg.snap.draw
          ? msg.snap.draw.chat.length
          : scope === 'lobby'
          ? msg.snap.chat.filter((m) => m.channel === 'party').length
          : 0;

      if (scope !== state.lastChatScope || (scope !== 'lobby' && scope !== 'mafia')) {
        state.lastChatScope = scope;
        state.lastChatCount = chatCount;
        state.unreadChat = 0;
      } else if (state.mobileTab === 'chat') {
        state.unreadChat = 0;
        state.lastChatCount = chatCount;
      } else if (chatCount > state.lastChatCount) {
        state.unreadChat += chatCount - state.lastChatCount;
        state.lastChatCount = chatCount;
      } else {
        state.lastChatCount = chatCount;
      }

      if (msg.snap.notice) {
        showToast(msg.snap.notice, 'warn');
      }
      render();
    } else if (msg.t === 'error') {
      showToast(msg.msg, 'bad');
      if (!state.snap) {
        state.notice = msg.msg;
        state.connectingLabel = null;
        render();
      }
    }
  },
  onClose(reason) {
    state.connectingLabel = null;
    if (manualLeave) {
      manualLeave = false;
      return;
    }
    if (state.snap && state.savedSession) {
      // Screen off / app switch / transient drop: stay in UI & auto-reconnect
      scheduleAutoReconnect();
      return;
    }
    if (state.savedSession && !state.snap) {
      scheduleAutoReconnect();
      return;
    }
    state.notice = `Could not connect: ${reason}`;
    render();
  },
});

document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible' && !manualLeave && state.savedSession && !net.isConnected()) {
    reconnectAttempt = 0;
    clearReconnectTimer();
    connectResume();
  }
});

window.addEventListener('online', () => {
  if (!manualLeave && state.savedSession && !net.isConnected()) {
    reconnectAttempt = 0;
    clearReconnectTimer();
    connectResume();
  }
});

function renderModals(): void {
  modalRoot.innerHTML = state.snap
    ? renderRoomModalsHtml(state.modalOpen, fmtTime(timer.getRemainingMs()), state.snap.in_game)
    : '';
  modalRoot.querySelector('[data-modal-action="confirm-resume"]')?.addEventListener('click', () => {
    state.modalOpen = null;
    net.send({ t: 'pause', paused: false });
    renderModals();
  });
  modalRoot.querySelector('[data-modal-action="open-leave"]')?.addEventListener('click', () => {
    state.modalOpen = 'leave';
    renderModals();
  });
  modalRoot.querySelector('[data-modal-action="confirm-leave"]')?.addEventListener('click', () => {
    state.modalOpen = null;
    renderModals();
    leaveRoom();
  });
  modalRoot.querySelectorAll('[data-modal-action="close-modal"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.modalOpen = null;
      renderModals();
    });
  });
  if (state.modalOpen) {
    modalRoot.querySelector<HTMLButtonElement>(`#m-${state.modalOpen} button`)?.focus();
  }
}

window.addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape' && state.modalOpen) {
    state.modalOpen = null;
    renderModals();
    return;
  }
  const tag = (document.activeElement?.tagName ?? '').toUpperCase();
  if (tag === 'INPUT' || tag === 'TEXTAREA') return;

  const isMod = ev.ctrlKey || ev.metaKey;
  const k = ev.key.toLowerCase();
  const isUndo = (isMod && k === 'z' && !ev.shiftKey) || (!isMod && !ev.altKey && k === 'q');
  const isRedo = (isMod && (k === 'y' || (k === 'z' && ev.shiftKey))) || (!isMod && !ev.altKey && k === 'e');
  if (!isUndo && !isRedo) return;

  const snap = state.snap;
  if (snap?.in_game === 'draw' && snap.draw && snap.draw.can_draw && !snap.draw.paused) {
    ev.preventDefault();
    net.send({ t: isUndo ? 'undo_stroke' : 'redo_stroke' });
  } else if (snap?.in_game === 'phone' && snap.phone && snap.phone.phase === 'step' && snap.phone.step % 2 === 1 && !snap.phone.paused) {
    ev.preventDefault();
    if (isUndo && state.phoneLocalStrokes.length > 0) {
      const last = state.phoneLocalStrokes[state.phoneLocalStrokes.length - 1];
      state.phoneLocalStrokes = state.phoneLocalStrokes.slice(0, -1);
      state.phoneRedoStack = [...state.phoneRedoStack, last];
      net.send({ t: 'undo_stroke' });
      render();
    } else if (isRedo && state.phoneRedoStack.length > 0) {
      const next = state.phoneRedoStack[state.phoneRedoStack.length - 1];
      state.phoneRedoStack = state.phoneRedoStack.slice(0, -1);
      state.phoneLocalStrokes = [...state.phoneLocalStrokes, next];
      net.send({ t: 'redo_stroke' });
      render();
    }
  }
});

function send(msg: C2S): void {
  if (msg.t === 'pause') {
    if (msg.paused) {
      state.modalOpen = 'pause';
      renderModals();
      net.send(msg);
    } else if (state.modalOpen === null) {
      state.modalOpen = 'resume';
      renderModals();
    } else {
      state.modalOpen = null;
      renderModals();
      net.send(msg);
    }
    return;
  }
  net.send(msg);
}

function requestLeave(): void {
  state.modalOpen = 'leave';
  renderModals();
}

function resetChatUnread(): void {
  state.unreadChat = 0;
  state.lastChatCount = 0;
  state.lastChatScope = '';
}

function leaveRoom(): void {
  manualLeave = true;
  clearReconnectTimer();
  resetChatUnread();
  state.modalOpen = null;
  renderModals();
  net.send({ t: 'leave' });
  net.disconnect(true);
  clearSession();
  state.savedSession = null;
  state.snap = null;
  state.notice = 'You left the room.';
  window.history.replaceState(null, '', '/');
  render();
}

function shareLink(): void {
  if (!state.snap) return;
  const url = buildInviteUrl(state.snap.code);
  void shareOrCopyInvite(url, state.snap.code, showToast);
}

function connectCreate(): void {
  manualLeave = false;
  clearReconnectTimer();
  resetChatUnread();
  const name = state.name.trim() || 'Player';
  saveProfile(name, state.avatar);
  state.notice = null;
  net.connect(null, {
    t: 'hello',
    name,
    avatar: state.avatar,
    code: null,
    create: true,
    resume: null,
  });
}

function connectJoin(rawCode: string): void {
  manualLeave = false;
  clearReconnectTimer();
  resetChatUnread();
  const code = rawCode.trim().toUpperCase().replace(/[^A-Z0-9]/g, '');
  if (!code) {
    showToast('Enter a room code to join.', 'warn');
    return;
  }
  const name = state.name.trim() || 'Player';
  saveProfile(name, state.avatar);
  state.notice = null;
  net.connect(code, {
    t: 'hello',
    name,
    avatar: state.avatar,
    code,
    create: false,
    resume: null,
  });
}

function connectResume(): void {
  const s = state.savedSession;
  if (!s) return;
  const name = state.name.trim() || s.name || 'Player';
  state.notice = null;
  net.connect(s.code, {
    t: 'hello',
    name,
    avatar: state.avatar,
    code: s.code,
    create: false,
    resume: s.token,
  });
}

let lastViewKey = '';

function render(): void {
  // Preserve scroll positions and active text input focus & value across snapshot re-renders
  const snap = state.snap;
  const viewKey = `${snap?.in_game ?? 'welcome'}:${snap?.phase_seq ?? 0}:${snap?.mafia?.phase_seq ?? snap?.draw?.phase_seq ?? snap?.phone?.phase_seq ?? 0}:${snap?.phone?.reveal_index ?? 0}`;
  const sameView = viewKey === lastViewKey;
  lastViewKey = viewKey;

  const winScrollY = sameView ? window.scrollY : 0;
  const scrollSelectors = ['.col-players', '.col-center', '.col-chat', '.settings-scroll', '.mafia-player-grid', '.player-list'];
  const savedScrolls = scrollSelectors.map((sel) => {
    if (!sameView) return 0;
    const el = appRoot.querySelector<HTMLElement>(sel);
    return el ? el.scrollTop : 0;
  });

  const active = document.activeElement as HTMLInputElement | HTMLTextAreaElement | null;
  const activeId = active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA') ? active.id : null;
  const activeVal = activeId ? active!.value : null;
  const selStart = activeId ? active!.selectionStart : null;
  const selEnd = activeId ? active!.selectionEnd : null;

  if (snap?.in_game === 'draw' && snap.draw && snap.draw.phase === 'drawing' && activeDraw) {
    const dv = snap.draw;
    const drawKey = `${dv.phase}:${dv.phase_seq}:${state.mobileTab}:${state.drawerOpen}:${dv.paused ?? ''}:${dv.you_guessed}:${state.drawTool.color}:${state.drawTool.size}:${state.drawTool.eraser}:${state.drawTool.bucket}:${state.drawTool.customHex ?? ''}`;
    if (activeDraw.key === drawKey) {
      activeDraw.handle.update(dv.strokes, dv.can_draw && !dv.paused);
      const undoBtn = document.querySelector<HTMLButtonElement>('[data-action="canvas-undo"]');
      if (undoBtn) undoBtn.disabled = dv.strokes.length === 0;
      const chatList = document.getElementById('draw-chat-list');
      if (chatList) {
        chatList.innerHTML = renderChatMessagesHtml(dv.chat, snap.you);
        scrollChatToBottom(chatList);
      }
      return;
    }
  }

  if (cleanupCurrentScreen) {
    cleanupCurrentScreen();
    cleanupCurrentScreen = null;
  }
  activeDraw = null;

  if (!snap) {
    renderWelcomeScreen(
      appRoot,
      {
        name: state.name,
        avatar: state.avatar,
        joinCode: state.joinCode,
        connectingLabel: state.connectingLabel,
        notice: state.notice,
        savedSession: state.savedSession,
      },
      {
        onNameChange: (name) => {
          state.name = name;
          saveProfile(name, state.avatar);
        },
        onAvatarChange: (avatar) => {
          state.avatar = avatar;
          saveProfile(state.name, avatar);
          render();
        },
        onJoinCodeChange: (code) => {
          state.joinCode = code;
        },
        onCreateRoom: connectCreate,
        onJoinRoom: connectJoin,
        onResumeSession: connectResume,
        onForgetSession: () => {
          clearSession();
          state.savedSession = null;
          render();
        },
      }
    );
  } else if (snap.in_game === 'mafia' && snap.mafia) {
    renderMafiaScreen(appRoot, snap, snap.mafia, {
      mobileTab: state.mobileTab,
      drawerOpen: state.drawerOpen,
      unreadChat: state.unreadChat,
      sideTab: state.mafiaSideTab,
      remainingMs: timer.getRemainingMs(),
      timerFraction: timer.getFraction(),
      onMobileTab: (tab) => {
        state.mobileTab = tab;
        if (tab === 'chat') state.unreadChat = 0;
        render();
      },
      onSideTab: (tab) => {
        state.mafiaSideTab = tab;
        render();
      },
      onToggleDrawer: () => {
        state.drawerOpen = !state.drawerOpen;
        render();
      },
      onShareLink: shareLink,
      onLeave: requestLeave,
      send,
    });
  } else if (snap.in_game === 'draw' && snap.draw) {
    const dv = snap.draw;
    const res = renderDrawScreen(appRoot, snap, dv, {
      mobileTab: state.mobileTab,
      drawerOpen: state.drawerOpen,
      tool: state.drawTool,
      remainingMs: timer.getRemainingMs(),
      timerFraction: timer.getFraction(),
      onMobileTab: (tab) => {
        state.mobileTab = tab;
        render();
      },
      onToggleDrawer: () => {
        state.drawerOpen = !state.drawerOpen;
        render();
      },
      onToolChange: (tool) => {
        state.drawTool = tool;
        render();
      },
      onShareLink: shareLink,
      onLeave: requestLeave,
      send,
    });
    cleanupCurrentScreen = res.destroy;
    if (res.canvas && dv.phase === 'drawing') {
      activeDraw = {
        key: `${dv.phase}:${dv.phase_seq}:${state.mobileTab}:${state.drawerOpen}:${dv.paused ?? ''}:${dv.you_guessed}:${state.drawTool.color}:${state.drawTool.size}:${state.drawTool.eraser}:${state.drawTool.bucket}:${state.drawTool.customHex ?? ''}`,
        handle: res.canvas,
      };
    }
  } else if (snap.in_game === 'phone' && snap.phone) {
    cleanupCurrentScreen = renderPhoneScreen(appRoot, snap, snap.phone, {
      mobileTab: state.mobileTab,
      drawerOpen: state.drawerOpen,
      tool: state.drawTool,
      localStrokes: state.phoneLocalStrokes,
      textDraft: state.phoneTextDraft,
      remainingMs: timer.getRemainingMs(),
      timerFraction: timer.getFraction(),
      onMobileTab: (tab) => {
        state.mobileTab = tab;
        render();
      },
      onToggleDrawer: () => {
        state.drawerOpen = !state.drawerOpen;
        render();
      },
      onToolChange: (tool) => {
        state.drawTool = tool;
        render();
      },
      onLocalStroke: (stroke) => {
        state.phoneLocalStrokes = [...state.phoneLocalStrokes, stroke];
        state.phoneRedoStack = [];
      },
      onUndoLocal: () => {
        if (state.phoneLocalStrokes.length === 0) return;
        const last = state.phoneLocalStrokes[state.phoneLocalStrokes.length - 1];
        state.phoneLocalStrokes = state.phoneLocalStrokes.slice(0, -1);
        state.phoneRedoStack = [...state.phoneRedoStack, last];
        render();
      },
      onRedoLocal: () => {
        if (state.phoneRedoStack.length === 0) return;
        const next = state.phoneRedoStack[state.phoneRedoStack.length - 1];
        state.phoneRedoStack = state.phoneRedoStack.slice(0, -1);
        state.phoneLocalStrokes = [...state.phoneLocalStrokes, next];
        send({ t: 'redo_stroke' });
        render();
      },
      onClearLocal: () => {
        state.phoneLocalStrokes = [];
        state.phoneRedoStack = [];
        render();
      },
      onTextDraft: (text) => {
        state.phoneTextDraft = text;
      },
      onShareLink: shareLink,
      onLeave: requestLeave,
      send,
    });
  } else {
    renderLobbyScreen(appRoot, snap, {
      mobileTab: state.mobileTab,
      drawerOpen: state.drawerOpen,
      unreadChat: state.unreadChat,
      onMobileTab: (tab) => {
        state.mobileTab = tab;
        if (tab === 'chat') state.unreadChat = 0;
        render();
      },
      onToggleDrawer: () => {
        state.drawerOpen = !state.drawerOpen;
        render();
      },
      onShareLink: shareLink,
      onLeave: requestLeave,
      send,
    });
  }
  renderModals();

  // Restore scroll positions (or reset to 0 on view/phase change)
  scrollSelectors.forEach((sel, i) => {
    const el = appRoot.querySelector<HTMLElement>(sel);
    if (el) {
      el.scrollTop = sameView ? savedScrolls[i] : 0;
    }
  });
  window.scrollTo(0, winScrollY);

  // Restore active input focus & caret if still present
  if (activeId) {
    const el = document.getElementById(activeId) as HTMLInputElement | HTMLTextAreaElement | null;
    if (el && !el.disabled) {
      el.focus();
      if (activeVal !== null && activeId !== 'welcome-code' && activeId !== 'welcome-name') {
        el.value = activeVal;
      }
      if (selStart !== null && selEnd !== null) {
        try {
          el.setSelectionRange(selStart, selEnd);
        } catch {
          // ignore
        }
      }
    }
  }
}

let lastTickSec = -1;
let lastTickKey = '';

appRoot.addEventListener('click', (ev) => {
  const target = (ev.target as HTMLElement | null)?.closest<HTMLElement>('button, [data-action]');
  if (!target) return;
  if (target.dataset.action === 'toggle-mute') {
    const nowMuted = toggleMute();
    target.textContent = nowMuted ? '🔇' : '🔊';
    target.title = nowMuted ? 'Unmute sounds' : 'Mute sounds';
    target.setAttribute('aria-label', target.title);
    if (!nowMuted) playSound('click', 0.4);
    return;
  }
  if (target.tagName === 'BUTTON' && !(target as HTMLButtonElement).disabled) {
    playSound('click', 0.35);
  }
});

// Smooth 100ms timer tick for topbar clock & progress bar
window.setInterval(() => {
  if (!state.snap || !state.snap.in_game) {
    lastTickSec = -1;
    lastTickKey = '';
    return;
  }
  const remMs = timer.getRemainingMs();
  const paused = Boolean(state.snap.mafia?.paused ?? state.snap.draw?.paused ?? state.snap.phone?.paused);
  const key = `${state.snap.in_game}:${state.snap.mafia?.phase_seq ?? state.snap.draw?.phase_seq ?? state.snap.phone?.phase_seq ?? 0}`;
  if (key !== lastTickKey) {
    lastTickKey = key;
    lastTickSec = -1;
  }
  if (!paused && remMs > 0 && remMs <= 10000) {
    const sec = Math.ceil(remMs / 1000);
    if (sec !== lastTickSec) {
      lastTickSec = sec;
      playSound('tick', 0.45);
    }
  } else if (!paused && remMs <= 0 && lastTickSec === 1) {
    lastTickSec = 0;
    playSound('time_up', 0.65);
  }

  const textEl = document.getElementById('topbar-timer-text');
  const barEl = document.getElementById('topbar-timer-bar');
  const pillEl = document.getElementById('topbar-timer');
  if (textEl) {
    textEl.textContent = fmtTime(remMs);
  }
  if (barEl) {
    const frac = timer.getFraction();
    barEl.style.width = `${Math.round(frac * 100)}%`;
    if (pillEl) {
      pillEl.classList.toggle('is-low', frac < 0.2);
    }
  }
}, 100);

render();
