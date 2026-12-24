import { avatarSvg } from '../avatar';
import { renderChatBoxHtml, scrollChatToBottom } from '../components/chat';
import { renderTopBarHtml } from '../components/header';
import {
  ADVANCED_MAFIA,
  ADVANCED_NEUTRAL,
  ADVANCED_TOWN,
  MAX_PLAYERS,
  MIN_DRAW_PLAYERS,
  ROLE_META,
  computeMafiaSetup,
  presetMafiaCount,
  type C2S,
  type Role,
  type RoomConfig,
  type Snapshot,
} from '../protocol';
import { escapeHtml, fmtTime, modeTitle, playerName, playerOf } from '../utils';

export type MobileTab = 'game' | 'players' | 'chat';

export interface LobbyUiContext {
  mobileTab: MobileTab;
  drawerOpen: boolean;
  onMobileTab: (tab: MobileTab) => void;
  onToggleDrawer: () => void;
  onShareLink: () => void;
  onLeave: () => void;
  send: (msg: C2S) => void;
}

function renderRoleCheckbox(r: Role, cfg: RoomConfig, enabled: boolean, neutralBlocked: boolean, effN: number): string {
  const meta = ROLE_META[r];
  const key = meta.configKey;
  const checked = key ? Boolean(cfg[key]) : false;
  const desc = neutralBlocked ? `${meta.short} · needs 8+ players (now ${effN})` : meta.short;
  return `
    <label class="role-check ${checked ? 'is-checked' : ''} ${enabled ? '' : 'is-disabled'}">
      <input type="checkbox" data-cfg-role="${r}" ${checked ? 'checked' : ''} ${enabled ? '' : 'disabled'} />
      <span class="role-check-body">
        <span class="role-check-name">${escapeHtml(meta.name)}</span>
        <span class="role-check-desc">${escapeHtml(desc)}</span>
      </span>
    </label>
  `;
}

function renderStepper(id: string, label: string, valueText: string, enabled: boolean, canDec: boolean, canInc: boolean): string {
  return `
    <div class="stepper-row">
      <span class="stepper-label">${escapeHtml(label)}</span>
      <div class="stepper-ctrl">
        <button type="button" class="btn btn-secondary stepper-btn" data-step-id="${id}" data-step-dir="-1" ${enabled && canDec ? '' : 'disabled'}>-</button>
        <span class="stepper-val">${escapeHtml(valueText)}</span>
        <button type="button" class="btn btn-secondary stepper-btn" data-step-id="${id}" data-step-dir="1" ${enabled && canInc ? '' : 'disabled'}>+</button>
      </div>
    </div>
  `;
}

function renderRuleToggle(key: keyof RoomConfig, label: string, cfg: RoomConfig, isHost: boolean): string {
  const checked = Boolean(cfg[key]);
  return `
    <label class="rule-toggle ${isHost ? '' : 'is-disabled'}">
      <input type="checkbox" data-cfg-bool="${String(key)}" ${checked ? 'checked' : ''} ${isHost ? '' : 'disabled'} />
      <span>${escapeHtml(label)}</span>
    </label>
  `;
}

export function renderLobbyScreen(root: HTMLElement, snap: Snapshot, ctx: LobbyUiContext): void {
  const isHost = snap.host === snap.you;
  const me = playerOf(snap.players, snap.you);
  const cfg = snap.cfg;
  const effN = snap.players.filter((p) => p.is_bot || p.connected).length;
  const setup = computeMafiaSetup(cfg, effN);

  const subtitle = `Party lobby · ${snap.players.length} player${snap.players.length === 1 ? '' : 's'} · host is ${playerName(snap.players, snap.host)}`;

  const topbar = renderTopBarHtml({
    code: snap.code,
    title: 'Party lobby',
    subtitle,
    me,
    isHost,
    showDrawerToggle: true,
    drawerOpen: ctx.drawerOpen,
  });

  // Players column
  const playersHtml = `
    <section class="panel col-players ${ctx.mobileTab === 'players' ? 'is-mobile-active' : ''}">
      <div class="panel-head">
        <h3>Players</h3>
        <span class="muted-count ${snap.players.length >= MAX_PLAYERS ? 'is-warn' : ''}">${snap.players.length}/${MAX_PLAYERS}</span>
      </div>
      <div class="player-list">
        ${snap.players
          .map((p) => {
            const isYou = p.id === snap.you;
            return `
              <div class="player-row ${isYou ? 'is-you' : ''} ${!p.connected && !p.is_bot ? 'is-offline' : ''}">
                <div class="player-av">${avatarSvg(p.avatar, 36)}</div>
                <div class="player-info">
                  <div class="player-name">${escapeHtml(p.name)}</div>
                  <div class="player-badges">
                    ${p.id === snap.host ? '<span class="badge badge-warn">Host</span>' : ''}
                    ${isYou ? '<span class="badge badge-accent">You</span>' : ''}
                    ${p.is_bot ? '<span class="badge badge-cyan">Bot</span>' : ''}
                    ${p.ready ? '<span class="badge badge-good">Ready</span>' : '<span class="badge badge-muted">Not ready</span>'}
                    ${!p.connected && !p.is_bot ? '<span class="badge badge-bad">Offline</span>' : ''}
                  </div>
                </div>
                ${
                  isHost && !isYou && p.id !== snap.host
                    ? `<button type="button" class="btn btn-pill btn-icon-sm" data-action="${p.is_bot ? 'remove-bot' : 'kick'}" data-player-id="${p.id}" title="${p.is_bot ? 'Remove bot' : 'Kick player'}">✕</button>`
                    : ''
                }
              </div>
            `;
          })
          .join('')}
      </div>
      <div class="panel-foot">
        ${
          isHost
            ? `<button type="button" class="btn btn-ghost btn-full" data-action="add-bot" ${snap.players.length >= MAX_PLAYERS ? 'disabled' : ''}>
                ${snap.players.length >= MAX_PLAYERS ? 'Room is full (20/20)' : '+ Add a bot player'}
              </button>`
            : `<div class="foot-hint">The host can add bot players.</div>`
        }
        <div class="foot-hint">Bots ready up automatically for solo testing.</div>
      </div>
    </section>
  `;

  // Center settings
  let settingsHtml = '';
  if (snap.mode === 'draw') {
    settingsHtml = `
      <div class="panel-inset info-card">
        <div class="info-card-title">Draw &amp; Guess</div>
        <p>One player is secretly shown a word and draws it on the shared canvas. Everyone else types guesses in the chat — faster guesses score more points.</p>
      </div>
      <div class="section-label">GAME SETTINGS ${isHost ? '' : '(HOST ONLY)'}</div>
      ${renderStepper('draw_rounds', 'Rounds', String(cfg.draw_rounds), isHost, cfg.draw_rounds > 1, cfg.draw_rounds < 8)}
      ${renderStepper('draw_secs', 'Drawing time', fmtTime(cfg.draw_secs * 1000), isHost, cfg.draw_secs > 30, cfg.draw_secs < 240)}
      <p class="foot-hint">Each round every player draws once. Word choices stay private to the drawer.</p>
    `;
  } else if (snap.mode === 'phone') {
    settingsHtml = `
      <div class="panel-inset info-card">
        <div class="info-card-title">Telephone</div>
        <p>Everyone writes a prompt, then prompts pass around the room: prompt → drawing → description → drawing… At the end, the host walks through the reveal.</p>
      </div>
      <div class="section-label">GAME SETTINGS ${isHost ? '' : '(HOST ONLY)'}</div>
      ${renderStepper('phone_rounds', 'Rounds (laps)', String(cfg.phone_rounds), isHost, cfg.phone_rounds > 1, cfg.phone_rounds < 4)}
      ${renderStepper('phone_prompt_secs', 'Prompt time', fmtTime(cfg.phone_prompt_secs * 1000), isHost, cfg.phone_prompt_secs > 10, cfg.phone_prompt_secs < 120)}
      ${renderStepper('phone_draw_secs', 'Drawing time', fmtTime(cfg.phone_draw_secs * 1000), isHost, cfg.phone_draw_secs > 20, cfg.phone_draw_secs < 180)}
      ${renderStepper('phone_describe_secs', 'Describe time', fmtTime(cfg.phone_describe_secs * 1000), isHost, cfg.phone_describe_secs > 10, cfg.phone_describe_secs < 120)}
      <p class="foot-hint">Everyone plays at the same time — a step ends early when everyone has submitted.</p>
    `;
  } else {
    const neutralOk = effN >= 8;
    settingsHtml = `
      <div class="panel-inset setup-summary">
        <div class="setup-summary-head">
          <span class="eyebrow">ROLE SETUP FOR ${effN} ${effN === 1 ? 'PLAYER' : 'PLAYERS'}</span>
          <span class="setup-mode-tag">${cfg.preset_custom ? 'Custom' : 'Recommended preset'}</span>
        </div>
        <div class="setup-summary-text">${escapeHtml(setup.summary)}</div>
        ${setup.errors.map((e) => `<div class="setup-err">● ${escapeHtml(e)}</div>`).join('')}
        ${setup.warnings.map((w) => `<div class="setup-warn">! ${escapeHtml(w)}</div>`).join('')}
      </div>

      <div class="preset-bar">
        <div class="btn-group">
          <button type="button" class="btn ${!cfg.preset_custom ? 'btn-primary' : 'btn-secondary'}" data-action="preset-mode" data-custom="0" ${isHost && cfg.preset_custom ? '' : 'disabled'}>Preset</button>
          <button type="button" class="btn ${cfg.preset_custom ? 'btn-primary' : 'btn-secondary'}" data-action="preset-mode" data-custom="1" ${isHost && !cfg.preset_custom ? '' : 'disabled'}>Custom setup</button>
        </div>
        ${
          cfg.preset_custom
            ? renderStepper('mafia_count', 'Mafiosi', String(cfg.mafia_count), isHost, cfg.mafia_count > 1, cfg.mafia_count < 10)
            : `<span class="foot-hint">Recommended for current player count</span>`
        }
      </div>

      <div class="roles-columns">
        <div>
          <div class="section-label is-good">TOWN ROLES</div>
          <div class="locked-role"><span>✓ Detective</span><span class="locked-tag">Required</span></div>
          <div class="locked-role"><span>✓ Doctor</span><span class="locked-tag">Required</span></div>
          <div class="locked-role"><span>✓ Villager</span><span class="locked-tag">×${setup.villagers}</span></div>
          ${ADVANCED_TOWN.map((r) => renderRoleCheckbox(r, cfg, isHost, false, effN)).join('')}
        </div>
        <div>
          <div class="section-label is-bad">MAFIA ROLES</div>
          <div class="locked-role"><span>✓ Mafioso</span><span class="locked-tag">×${setup.mafia}</span></div>
          ${ADVANCED_MAFIA.map((r) => renderRoleCheckbox(r, cfg, isHost, false, effN)).join('')}

          <div class="section-label is-warn" style="margin-top:14px">NEUTRAL ROLES · 8+ PLAYERS</div>
          ${ADVANCED_NEUTRAL.map((r) => renderRoleCheckbox(r, cfg, isHost && neutralOk, !neutralOk, effN)).join('')}
        </div>
      </div>

      <div class="section-label" style="margin-top:16px">ROLE TUNING</div>
      <div class="two-col-grid">
        ${renderStepper('vigilante_shots', 'Vigilante shots', String(cfg.vigilante_shots), isHost && cfg.vigilante, cfg.vigilante_shots > 1, cfg.vigilante_shots < 5)}
        ${renderStepper('janitor_uses', 'Janitor uses', String(cfg.janitor_uses), isHost && cfg.janitor, cfg.janitor_uses > 1, cfg.janitor_uses < 5)}
        ${renderStepper('mason_count', 'Mason count', String(cfg.mason_count), isHost && cfg.mason, cfg.mason_count > 2, cfg.mason_count < 6)}
      </div>

      <div class="section-label" style="margin-top:16px">RULES</div>
      <div class="two-col-grid">
        ${renderRuleToggle('reveal_roles', 'Reveal roles on death', cfg, isHost)}
        ${renderRuleToggle('public_votes', 'Public Day votes', cfg, isHost)}
        ${renderRuleToggle('dead_chat', 'Dead players can chat', cfg, isHost)}
        ${renderRuleToggle('mayor_public', 'Mayor is public', cfg, isHost)}
        ${renderRuleToggle('doctor_self_protect', 'Doctor may self-protect', cfg, isHost)}
        ${renderRuleToggle('doctor_repeat_protect', 'Doctor may repeat protects', cfg, isHost)}
        ${renderRuleToggle('medium_enabled', 'Medium can talk to the dead', cfg, isHost)}
      </div>

      <div class="section-label" style="margin-top:16px">TIMERS &amp; DISCONNECTS</div>
      <div class="two-col-grid">
        ${renderStepper('discussion_secs', 'Discussion', fmtTime(cfg.discussion_secs * 1000), isHost, cfg.discussion_secs > 15, cfg.discussion_secs < 600)}
        ${renderStepper('voting_secs', 'Voting', fmtTime(cfg.voting_secs * 1000), isHost, cfg.voting_secs > 10, cfg.voting_secs < 300)}
        ${renderStepper('night_secs', 'Night', fmtTime(cfg.night_secs * 1000), isHost, cfg.night_secs > 10, cfg.night_secs < 180)}
        ${renderStepper('disconnect_secs', 'Disconnect timeout', fmtTime(cfg.disconnect_secs * 1000), isHost, cfg.disconnect_secs > 15, cfg.disconnect_secs < 600)}
      </div>
    `;
  }

  // Gate checks for Start
  const notReady = snap.players.filter((p) => !p.is_bot && p.connected && !p.ready).map((p) => p.name);
  const gateErrors: string[] = [];
  if (snap.mode === 'mafia') {
    gateErrors.push(...setup.errors);
  } else if (snap.mode === 'draw' && effN < MIN_DRAW_PLAYERS) {
    gateErrors.push(`Draw & Guess needs at least ${MIN_DRAW_PLAYERS} players (currently ${effN}).`);
  } else if (snap.mode === 'phone' && effN < 2) {
    gateErrors.push(`Telephone needs at least 2 players (currently ${effN}).`);
  }

  const canStart = gateErrors.length === 0 && notReady.length === 0;
  const canOverride = gateErrors.length === 0 && notReady.length > 0;
  const readyMe = me?.ready ?? false;

  const centerHtml = `
    <section class="panel col-center ${ctx.mobileTab === 'game' ? 'is-mobile-active' : ''}">
      <div class="mode-selector">
        ${(
          [
            ['mafia', 'Mafia', '5–20 players', '🎭', 'is-bad'],
            ['draw', 'Draw & Guess', '2–20 players', '✏️', 'is-cyan'],
            ['phone', 'Telephone', '2–20 players', '📞', 'is-warn'],
          ] as const
        )
          .map(
            ([m, label, sub, icon, cls]) => `
            <button
              type="button"
              class="mode-tab ${snap.mode === m ? `is-selected ${cls}` : ''}"
              data-action="set-mode"
              data-mode="${m}"
              ${isHost ? '' : 'disabled'}
            >
              <span class="mode-tab-icon">${icon}</span>
              <span class="mode-tab-text">
                <strong>${label}</strong>
                <small>${sub}</small>
              </span>
            </button>
          `
          )
          .join('')}
      </div>

      <div class="settings-scroll">${settingsHtml}</div>

      <div class="lobby-action-bar">
        <button type="button" class="btn ${readyMe ? 'btn-good' : 'btn-secondary'} ready-btn" data-action="toggle-ready">
          ${readyMe ? 'Ready ✓' : "I'm Ready"}
        </button>

        <div class="lobby-status-msg">
          ${
            gateErrors.length > 0
              ? `<span class="text-bad">${escapeHtml(gateErrors[0])}</span>`
              : notReady.length > 0
              ? `<span class="text-warn">Waiting on: ${escapeHtml(notReady.join(', '))}</span>`
              : `<span class="text-good">Everyone is ready! (${effN} players · ${escapeHtml(modeTitle(snap.mode))})</span>`
          }
        </div>

        ${
          isHost
            ? canOverride
              ? `<button type="button" class="btn btn-primary start-btn" data-action="start-override">Start anyway</button>`
              : `<button type="button" class="btn btn-good start-btn" data-action="start-game" ${canStart ? '' : 'disabled'}>Start game</button>`
            : ''
        }
      </div>
    </section>
  `;

  const partyMsgs = snap.chat.filter((m) => m.channel === 'party');
  const chatHtml = `
    <section class="panel col-chat ${ctx.mobileTab === 'chat' ? 'is-mobile-active' : ''} ${ctx.drawerOpen ? 'is-drawer-open' : ''}">
      <div class="panel-head">
        <h3>Party chat</h3>
        <span class="muted-count">everyone sees this</span>
      </div>
      ${renderChatBoxHtml({
        idPrefix: 'lobby-chat',
        msgs: partyMsgs,
        youId: snap.you,
        canSend: true,
        placeholder: 'Say something…',
        maxLen: 240,
      })}
    </section>
  `;

  const mobileTabsHtml = `
    <nav class="mobile-tabs" aria-label="Lobby sections">
      <button type="button" class="mobile-tab ${ctx.mobileTab === 'game' ? 'is-active' : ''}" data-mobile-tab="game">Game</button>
      <button type="button" class="mobile-tab ${ctx.mobileTab === 'players' ? 'is-active' : ''}" data-mobile-tab="players">Players (${snap.players.length})</button>
      <button type="button" class="mobile-tab ${ctx.mobileTab === 'chat' ? 'is-active' : ''}" data-mobile-tab="chat">Chat</button>
    </nav>
  `;

  root.innerHTML = `
    <div class="app-shell">
      ${topbar}
      <main class="three-col-layout lobby-layout">
        ${playersHtml}
        ${centerHtml}
        ${chatHtml}
      </main>
      ${ctx.drawerOpen ? `<div class="drawer-backdrop" data-action="close-drawer"></div>` : ''}
      ${mobileTabsHtml}
    </div>
  `;

  scrollChatToBottom(root.querySelector('#lobby-chat-list'));

  // Bind events
  root.querySelector('[data-action="share-link"]')?.addEventListener('click', ctx.onShareLink);
  root.querySelector('[data-action="leave-room"]')?.addEventListener('click', ctx.onLeave);
  root.querySelector('[data-action="toggle-drawer"]')?.addEventListener('click', ctx.onToggleDrawer);
  root.querySelector('[data-action="close-drawer"]')?.addEventListener('click', ctx.onToggleDrawer);

  root.querySelectorAll<HTMLElement>('[data-mobile-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const tab = btn.dataset.mobileTab as MobileTab;
      if (tab) ctx.onMobileTab(tab);
    });
  });

  root.querySelector('[data-action="add-bot"]')?.addEventListener('click', () => ctx.send({ t: 'add_bot' }));
  root.querySelectorAll<HTMLElement>('[data-action="remove-bot"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = Number(btn.dataset.playerId);
      ctx.send({ t: 'remove_bot', id });
    });
  });
  root.querySelectorAll<HTMLElement>('[data-action="kick"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = Number(btn.dataset.playerId);
      ctx.send({ t: 'kick', id });
    });
  });

  root.querySelectorAll<HTMLElement>('[data-action="set-mode"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const mode = btn.dataset.mode;
      if (mode && mode !== snap.mode) ctx.send({ t: 'set_mode', mode });
    });
  });

  root.querySelector('[data-action="toggle-ready"]')?.addEventListener('click', () => ctx.send({ t: 'ready' }));
  root.querySelector('[data-action="start-game"]')?.addEventListener('click', () => ctx.send({ t: 'start', override_ready: false }));
  root.querySelector('[data-action="start-override"]')?.addEventListener('click', () => ctx.send({ t: 'start', override_ready: true }));

  const pushCfg = (mutate: (next: RoomConfig) => void) => {
    if (!isHost) return;
    const next: RoomConfig = { ...cfg };
    mutate(next);
    ctx.send({ t: 'config', cfg: next });
  };

  root.querySelectorAll<HTMLElement>('[data-action="preset-mode"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const custom = btn.dataset.custom === '1';
      pushCfg((c) => {
        c.preset_custom = custom;
        if (custom) c.mafia_count = presetMafiaCount(effN);
      });
    });
  });

  root.querySelectorAll<HTMLInputElement>('[data-cfg-role]').forEach((inp) => {
    inp.addEventListener('change', () => {
      const r = inp.dataset.cfgRole as Role;
      const key = ROLE_META[r]?.configKey;
      if (!key) return;
      pushCfg((c) => {
        (c as unknown as Record<string, unknown>)[key] = inp.checked;
      });
    });
  });

  root.querySelectorAll<HTMLInputElement>('[data-cfg-bool]').forEach((inp) => {
    inp.addEventListener('change', () => {
      const key = inp.dataset.cfgBool as keyof RoomConfig;
      pushCfg((c) => {
        (c as unknown as Record<string, unknown>)[key] = inp.checked;
      });
    });
  });

  root.querySelectorAll<HTMLElement>('[data-step-id]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = btn.dataset.stepId;
      const dir = Number(btn.dataset.stepDir);
      pushCfg((c) => {
        switch (id) {
          case 'mafia_count':
            c.mafia_count = Math.max(1, Math.min(10, c.mafia_count + dir));
            break;
          case 'vigilante_shots':
            c.vigilante_shots = Math.max(1, Math.min(5, c.vigilante_shots + dir));
            break;
          case 'janitor_uses':
            c.janitor_uses = Math.max(1, Math.min(5, c.janitor_uses + dir));
            break;
          case 'mason_count':
            c.mason_count = Math.max(2, Math.min(6, c.mason_count + dir));
            break;
          case 'discussion_secs':
            c.discussion_secs = Math.max(15, Math.min(600, c.discussion_secs + dir * 15));
            break;
          case 'voting_secs':
            c.voting_secs = Math.max(10, Math.min(300, c.voting_secs + dir * 5));
            break;
          case 'night_secs':
            c.night_secs = Math.max(10, Math.min(180, c.night_secs + dir * 5));
            break;
          case 'disconnect_secs':
            c.disconnect_secs = Math.max(15, Math.min(600, c.disconnect_secs + dir * 15));
            break;
          case 'draw_rounds':
            c.draw_rounds = Math.max(1, Math.min(8, c.draw_rounds + dir));
            break;
          case 'draw_secs':
            c.draw_secs = Math.max(30, Math.min(240, c.draw_secs + dir * 10));
            break;
          case 'phone_rounds':
            c.phone_rounds = Math.max(1, Math.min(4, c.phone_rounds + dir));
            break;
          case 'phone_prompt_secs':
            c.phone_prompt_secs = Math.max(10, Math.min(120, c.phone_prompt_secs + dir * 5));
            break;
          case 'phone_draw_secs':
            c.phone_draw_secs = Math.max(20, Math.min(180, c.phone_draw_secs + dir * 10));
            break;
          case 'phone_describe_secs':
            c.phone_describe_secs = Math.max(10, Math.min(120, c.phone_describe_secs + dir * 5));
            break;
        }
      });
    });
  });

  root.querySelector<HTMLFormElement>('[data-chat-form="lobby-chat"]')?.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const inp = root.querySelector<HTMLInputElement>('#lobby-chat-input');
    const text = inp?.value.trim() ?? '';
    if (text) {
      ctx.send({ t: 'chat', text });
      if (inp) inp.value = '';
    }
  });
}
