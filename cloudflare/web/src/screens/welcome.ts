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

export function renderWelcomeScreen(root: HTMLElement, state: WelcomeState, handlers: WelcomeHandlers): void {
  const displayName = state.name.trim() || 'Alex';
  const bodyLabel = AVATAR_BODIES[state.avatar.body % AVATAR_BODIES.length];
  const hatLabel = AVATAR_HATS[state.avatar.hat % AVATAR_HATS.length];
  const busy = state.connectingLabel !== null;

  root.innerHTML = `
    <div class="welcome-shell">
      <div class="welcome-grid">
        <section class="welcome-hero">
          <div class="brand-row">
            ${logoSvg(52)}
            <h1 class="brand-title">GameGG<span class="brand-dot"></span></h1>
          </div>
          <p class="hero-tagline">One room. Three party games.</p>
          <p class="hero-sub">Up to 20 friends, no account, and one character that follows you everywhere.</p>

          <div class="mode-cards">
            <div class="mode-card">
              <div class="mode-icon is-pink">🎭</div>
              <div>
                <div class="mode-card-title">Mafia</div>
                <div class="mode-card-desc">Hidden roles, a nervous town and a Night kill. 5–20 players, 19 optional roles.</div>
              </div>
            </div>
            <div class="mode-card">
              <div class="mode-icon is-cyan">✏️</div>
              <div>
                <div class="mode-card-title">Draw &amp; Guess</div>
                <div class="mode-card-desc">One player draws, everyone else races to guess the word. Faster = more points.</div>
              </div>
            </div>
            <div class="mode-card">
              <div class="mode-icon is-warn">📞</div>
              <div>
                <div class="mode-card-title">Telephone</div>
                <div class="mode-card-desc">A drawing chain: prompts become doodles, doodles become wild descriptions.</div>
              </div>
            </div>
          </div>

          <div class="panel-inset how-box">
            <div class="eyebrow">HOW IT WORKS</div>
            <p class="how-text">
              The lobby doubles as a party chatroom. Pick a mode, ready up and talk; the host runs the settings.
              The server is authoritative and keeps every hidden role secret — you only ever see what your role is allowed to know.
            </p>
          </div>
        </section>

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
                <div class="char-stage-circle" id="welcome-stage-av">${avatarSvg(state.avatar, 76)}</div>
                <div class="char-stage-meta" id="welcome-stage-meta">${escapeHtml(bodyLabel)} · ${escapeHtml(hatLabel)}</div>
              </div>

              <div class="char-pickers">
                <div class="picker-row">
                  <span class="picker-label">Color</span>
                  <div class="picker-items">
                    ${AVATAR_COLORS.map(
                      (hex, idx) => `
                        <button
                          type="button"
                          class="color-dot ${state.avatar.color === idx ? 'is-selected' : ''}"
                          style="--dot:${hex}"
                          data-av-color="${idx}"
                          aria-label="Color ${idx + 1}"
                        ></button>
                      `
                    ).join('')}
                  </div>
                </div>

                <div class="picker-row">
                  <span class="picker-label">Body</span>
                  <div class="picker-items">
                    ${AVATAR_BODIES.map(
                      (lbl, idx) => `
                        <button
                          type="button"
                          class="char-opt ${state.avatar.body === idx ? 'is-selected' : ''}"
                          data-av-body="${idx}"
                          title="${escapeHtml(lbl)}"
                        >${avatarSvg({ ...state.avatar, body: idx, hat: 0 }, 28)}</button>
                      `
                    ).join('')}
                  </div>
                </div>

                <div class="picker-row">
                  <span class="picker-label">Hat</span>
                  <div class="picker-items">
                    ${AVATAR_HATS.map(
                      (lbl, idx) => `
                        <button
                          type="button"
                          class="char-opt ${state.avatar.hat === idx ? 'is-selected' : ''}"
                          data-av-hat="${idx}"
                          title="${escapeHtml(lbl)}"
                        >${avatarSvg({ ...state.avatar, hat: idx }, 26)}</button>
                      `
                    ).join('')}
                  </div>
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
      </div>
    </div>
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

  root.querySelectorAll<HTMLElement>('[data-av-color]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const color = Number(btn.dataset.avColor);
      handlers.onAvatarChange({ ...state.avatar, color });
    });
  });
  root.querySelectorAll<HTMLElement>('[data-av-body]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const body = Number(btn.dataset.avBody);
      handlers.onAvatarChange({ ...state.avatar, body });
    });
  });
  root.querySelectorAll<HTMLElement>('[data-av-hat]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const hat = Number(btn.dataset.avHat);
      handlers.onAvatarChange({ ...state.avatar, hat });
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
