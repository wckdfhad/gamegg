import { avatarSvg, logoSvg } from '../avatar';
import type { SavedSession } from '../net';
import { AVATAR_BODIES, AVATAR_COLORS, AVATAR_HATS, type Avatar } from '../protocol';
import { escapeHtml } from '../utils';

export interface WelcomeState {
  name: string;
  avatar: Avatar;
  joinCode: string;
  connectingLabel: string | null;
  notice: string | null;
  savedSession: SavedSession | null;
}

export interface WelcomeHandlers {
  onNameChange: (name: string) => void;
  onAvatarChange: (avatar: Avatar) => void;
  onJoinCodeChange: (code: string) => void;
  onCreateRoom: () => void;
  onJoinRoom: (code: string) => void;
  onResumeSession: () => void;
  onForgetSession: () => void;
}

const COLOR_NAMES = ['Purple', 'Cyan', 'Mint', 'Gold', 'Coral', 'Pink', 'Blue', 'Lavender'];

export function renderWelcomeScreen(root: HTMLElement, state: WelcomeState, handlers: WelcomeHandlers): void {
  const displayName = state.name.trim() || 'Alex';
  const colorIdx = state.avatar.color % AVATAR_COLORS.length;
  const bodyIdx = state.avatar.body % AVATAR_BODIES.length;
  const hatIdx = state.avatar.hat % AVATAR_HATS.length;
  const bodyLabel = AVATAR_BODIES[bodyIdx];
  const hatLabel = AVATAR_HATS[hatIdx];
  const busy = state.connectingLabel !== null;

  root.innerHTML = `
    <main class="one-screen">
      <div class="one-left">
        <a class="site-logo" href="/">
          ${logoSvg(34)}
          <span>GameGG</span>
        </a>
        <div class="one-copy">
          <h1 class="brand-title">One room.<br>Three games.</h1>
          <p>Up to 20 friends, no account needed.</p>
        </div>
        <ul class="one-games">
          <li class="g1"><b>Mafia</b><span>5–20 players</span></li>
          <li class="g2"><b>Draw &amp; Guess</b><span>2–20 players</span></li>
          <li class="g3"><b>Telephone</b><span>2–20 players</span></li>
        </ul>
      </div>

      <section class="panel welcome-form-panel">
        <h2 class="panel-heading">Join the party</h2>
        <p class="panel-sub">Pick a display name and a character — they show up in the lobby and every game.</p>

        ${
          state.notice
            ? `<div class="banner banner-warn" role="alert">${escapeHtml(state.notice)}</div>`
            : ''
        }

        ${
          state.savedSession
            ? `<div class="banner banner-accent reconnect-banner">
                <div class="reconnect-info">
                  <strong>Previous session found</strong>
                  <span>Room <code>${escapeHtml(state.savedSession.code)}</code> as ${escapeHtml(state.savedSession.name)}</span>
                </div>
                <div class="reconnect-actions">
                  <button type="button" class="btn btn-primary" data-action="resume" ${busy ? 'disabled' : ''}>Resume</button>
                  <button type="button" class="btn btn-ghost" data-action="forget" ${busy ? 'disabled' : ''}>Forget</button>
                </div>
              </div>`
            : ''
        }

        <div class="field-group">
          <label class="field-label" for="welcome-name">DISPLAY NAME</label>
          <div class="name-row">
            <input
              id="welcome-name"
              type="text"
              class="input"
              maxlength="16"
              placeholder="e.g. Alex"
              value="${escapeHtml(state.name)}"
              autocomplete="nickname"
              ${busy ? 'disabled' : ''}
            />
            <div class="name-preview">
              <span id="welcome-preview-av">${avatarSvg(state.avatar, 36)}</span>
              <span id="welcome-preview-name" class="name-preview-text">${escapeHtml(displayName)}</span>
            </div>
          </div>
        </div>

        <div class="field-group">
          <div class="field-label">YOUR CHARACTER</div>
          <div class="character-customizer">
            <div class="char-stage panel-inset">
              <div class="char-stage-circle">${avatarSvg(state.avatar, 76)}</div>
              <div class="char-stage-meta">${escapeHtml(bodyLabel)} · ${escapeHtml(hatLabel)}</div>
            </div>

            <div class="char-pickers">
              <div class="arrow-row">
                <span class="picker-label">Color</span>
                <button type="button" class="btn" data-av-step="color" data-dir="-1" aria-label="Previous color">&lt;</button>
                <output aria-live="polite">${escapeHtml(COLOR_NAMES[colorIdx] ?? 'Color')}</output>
                <button type="button" class="btn" data-av-step="color" data-dir="1" aria-label="Next color">&gt;</button>
              </div>
              <div class="arrow-row">
                <span class="picker-label">Body</span>
                <button type="button" class="btn" data-av-step="body" data-dir="-1" aria-label="Previous body">&lt;</button>
                <output aria-live="polite">${escapeHtml(bodyLabel)}</output>
                <button type="button" class="btn" data-av-step="body" data-dir="1" aria-label="Next body">&gt;</button>
              </div>
              <div class="arrow-row">
                <span class="picker-label">Hat</span>
                <button type="button" class="btn" data-av-step="hat" data-dir="-1" aria-label="Previous hat">&lt;</button>
                <output aria-live="polite">${escapeHtml(hatLabel)}</output>
                <button type="button" class="btn" data-av-step="hat" data-dir="1" aria-label="Next hat">&gt;</button>
              </div>
            </div>
          </div>
        </div>

        <div class="welcome-actions">
          <button type="button" class="btn btn-primary btn-lg create-btn" data-action="create" ${busy ? 'disabled' : ''}>
            ${busy && state.connectingLabel?.includes('Creating') ? escapeHtml(state.connectingLabel) : 'Create Room'}
          </button>

          <div class="join-divider"><span>or join with a room code</span></div>

          <form class="join-form" id="welcome-join-form">
            <input
              id="welcome-code"
              type="text"
              class="input code-input"
              maxlength="6"
              placeholder="ROOM CODE"
              value="${escapeHtml(state.joinCode)}"
              autocomplete="off"
              autocapitalize="characters"
              ${busy ? 'disabled' : ''}
            />
            <button type="submit" class="btn btn-good btn-lg" ${busy ? 'disabled' : ''}>
              ${busy && state.connectingLabel?.includes('Joining') ? escapeHtml(state.connectingLabel) : 'Join Room'}
            </button>
          </form>
        </div>
      </section>
    </main>
  `;

  const nameInput = root.querySelector<HTMLInputElement>('#welcome-name');
  nameInput?.addEventListener('input', () => {
    const val = nameInput.value;
    handlers.onNameChange(val);
    const preview = root.querySelector('#welcome-preview-name');
    if (preview) preview.textContent = val.trim() || 'Alex';
  });

  const codeInput = root.querySelector<HTMLInputElement>('#welcome-code');
  codeInput?.addEventListener('input', () => {
    const cleaned = codeInput.value.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 6);
    if (codeInput.value !== cleaned) codeInput.value = cleaned;
    handlers.onJoinCodeChange(cleaned);
  });

  root.querySelectorAll<HTMLElement>('[data-av-step]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.dataset.avStep as 'color' | 'body' | 'hat';
      const dir = Number(btn.dataset.dir);
      const len = key === 'color' ? AVATAR_COLORS.length : key === 'body' ? AVATAR_BODIES.length : AVATAR_HATS.length;
      const cur = state.avatar[key];
      handlers.onAvatarChange({ ...state.avatar, [key]: (cur + dir + len) % len });
    });
  });

  root.querySelector('[data-action="create"]')?.addEventListener('click', handlers.onCreateRoom);
  root.querySelector('[data-action="resume"]')?.addEventListener('click', handlers.onResumeSession);
  root.querySelector('[data-action="forget"]')?.addEventListener('click', handlers.onForgetSession);

  root.querySelector('#welcome-join-form')?.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const code = (codeInput?.value ?? state.joinCode).trim().toUpperCase();
    handlers.onJoinRoom(code);
  });
}
