import { avatarSvg } from '../avatar';
import { renderChatBoxHtml, scrollChatToBottom } from '../components/chat';
import { renderTopBarHtml } from '../components/header';
import {
  ROLE_META,
  type C2S,
  type ChatMsg,
  type MafiaView,
  type Snapshot,
} from '../protocol';
import { escapeHtml, formatPaused, playerName, playerOf } from '../utils';
import type { MobileTab } from './lobby';

export interface MafiaUiContext {
  mobileTab: MobileTab;
  drawerOpen: boolean;
  sideTab: 'public' | 'mafia' | 'dead' | 'seance' | 'log';
  remainingMs: number;
  timerFraction: number;
  onMobileTab: (tab: MobileTab) => void;
  onSideTab: (tab: 'public' | 'mafia' | 'dead' | 'seance' | 'log') => void;
  onToggleDrawer: () => void;
  onShareLink: () => void;
  onLeave: () => void;
  send: (msg: C2S) => void;
}

function phaseTitle(mv: MafiaView): string {
  switch (mv.phase) {
    case 'night':
      return `Night ${mv.day}`;
    case 'discussion':
      return `Day ${mv.day} · Discussion`;
    case 'voting':
      return `Day ${mv.day} · Voting`;
    case 'ended':
      return 'Game over';
    default:
      return `Day ${mv.day}`;
  }
}

function teamClass(team: string): string {
  if (team === 'Mafia') return 'is-bad';
  if (team === 'Neutral') return 'is-warn';
  return 'is-good';
}

export function renderMafiaScreen(root: HTMLElement, snap: Snapshot, mv: MafiaView, ctx: MafiaUiContext): void {
  const isHost = snap.host === snap.you || snap.host === mv.host_id;
  const me = playerOf(snap.players, snap.you);
  const paused = mv.paused;
  const roleMeta = ROLE_META[mv.role];

  const topbar = renderTopBarHtml({
    code: snap.code,
    title: mv.finished ? 'Mafia · Results' : `Mafia · ${phaseTitle(mv)}`,
    subtitle: `Room ${snap.code} · Day ${Math.max(1, mv.day)} · ${mv.living_count} alive of ${mv.players.length}`,
    me,
    isHost,
    showTimer: !mv.finished,
    remainingMs: ctx.remainingMs,
    timerFraction: ctx.timerFraction,
    paused,
    canPause: !mv.finished,
    showDrawerToggle: true,
    drawerOpen: ctx.drawerOpen,
  });

  if (mv.finished) {
    root.innerHTML = `
      <div class="app-shell">
        ${topbar}
        <main class="results-layout">
          <section class="panel results-hero">
            <div class="eyebrow">GAME OVER</div>
            <h2 class="results-winner ${teamClass(mv.winner ?? 'Town')}">${escapeHtml(mv.winner_label ?? `${mv.winner ?? 'Game'} wins!`)}</h2>
            <p class="results-sub">Lasted ${mv.total_days} day(s).</p>
            ${
              mv.personal_wins.length > 0
                ? `<div class="personal-wins-row">
                    ${mv.personal_wins
                      .map(([pid, lbl]) => `<span class="badge badge-warn">${escapeHtml(playerName(snap.players, pid))}: ${escapeHtml(lbl)}</span>`)
                      .join('')}
                  </div>`
                : ''
            }
            ${
              isHost
                ? `<button type="button" class="btn btn-primary btn-lg" data-action="play-again" style="margin-top:16px">Play Again</button>`
                : `<p class="foot-hint" style="margin-top:12px">Waiting for the host to return to the lobby…</p>`
            }
          </section>

          <section class="panel results-grid-panel">
            <h3>All Roles Revealed</h3>
            <div class="mafia-player-grid">
              ${mv.players
                .map((mp) => {
                  const pv = playerOf(snap.players, mp.id);
                  const rName = mp.role ? ROLE_META[mp.role]?.name ?? mp.role : 'Unknown';
                  const rTeam = mp.role ? ROLE_META[mp.role]?.team ?? 'Town' : 'Town';
                  return `
                    <div class="mafia-card ${mp.alive ? '' : 'is-dead'} ${mp.id === snap.you ? 'is-you' : ''}">
                      <div class="mafia-card-top">
                        ${pv ? avatarSvg(pv.avatar, 36) : ''}
                        <div>
                          <div class="mafia-card-name">${escapeHtml(playerName(snap.players, mp.id))} ${mp.id === snap.you ? '(you)' : ''}</div>
                          <div class="mafia-card-role ${teamClass(rTeam)}">${escapeHtml(rName)}</div>
                        </div>
                        <span class="badge ${mp.alive ? 'badge-good' : 'badge-muted'}">${mp.alive ? 'Alive' : 'Dead'}</span>
                      </div>
                      ${mp.role_note ? `<div class="mafia-card-note">${escapeHtml(mp.role_note)}</div>` : ''}
                    </div>
                  `;
                })
                .join('')}
            </div>
          </section>
        </main>
      </div>
    `;
    root.querySelector('[data-action="share-link"]')?.addEventListener('click', ctx.onShareLink);
    root.querySelector('[data-action="leave-room"]')?.addEventListener('click', ctx.onLeave);
    root.querySelector('[data-action="play-again"]')?.addEventListener('click', () => ctx.send({ t: 'play_again' }));
    return;
  }

  // Left column: Role card + Notes
  const leftHtml = `
    <section class="panel col-players ${ctx.mobileTab === 'players' ? 'is-mobile-active' : ''}">
      <div class="role-card ${teamClass(mv.team)}">
        <div class="role-card-head">
          <span class="eyebrow">YOUR ROLE</span>
          <span class="badge ${mv.team === 'Mafia' ? 'badge-bad' : mv.team === 'Neutral' ? 'badge-warn' : 'badge-good'}">${escapeHtml(mv.team)}</span>
        </div>
        <h2 class="role-title">${escapeHtml(roleMeta?.name ?? mv.role)}</h2>
        <div class="role-status ${mv.alive ? 'is-alive' : 'is-dead'}">${mv.alive ? 'Alive' : 'Dead'}</div>
        <p class="role-desc">${escapeHtml(mv.role_desc)}</p>

        ${mv.shots_left > 0 && mv.role === 'vigilante' ? `<div class="role-stat">Shots left: <strong>${mv.shots_left}</strong></div>` : ''}
        ${mv.janitor_left > 0 && mv.role === 'janitor' ? `<div class="role-stat">Conceals left: <strong>${mv.janitor_left}</strong></div>` : ''}
        ${
          mv.executioner_target != null
            ? `<div class="role-stat">Target: <strong>${escapeHtml(playerName(snap.players, mv.executioner_target))}</strong></div>`
            : ''
        }
        ${mv.personal_win ? `<div class="badge badge-warn" style="margin-top:8px">Personal win: ${escapeHtml(mv.personal_win)}</div>` : ''}
      </div>

      ${
        mv.mafia_roster.length > 0 || mv.teammates.length > 0
          ? `<div class="panel-inset side-subpanel">
              <div class="eyebrow">${escapeHtml(mv.team_label || 'TEAMMATES')}</div>
              <div class="teammate-list">
                ${
                  mv.mafia_roster.length > 0
                    ? mv.mafia_roster
                        .map(([id, r]) => `<div>${escapeHtml(playerName(snap.players, id))} · <span class="text-bad">${escapeHtml(ROLE_META[r]?.name ?? r)}</span></div>`)
                        .join('')
                    : mv.teammates.map((id) => `<div>${escapeHtml(playerName(snap.players, id))}</div>`).join('')
                }
              </div>
            </div>`
          : ''
      }

      ${
        mv.notes.length > 0
          ? `<div class="panel-inset side-subpanel">
              <div class="eyebrow">PRIVATE NOTES</div>
              <ul class="notes-list">
                ${mv.notes.map((n) => `<li>${escapeHtml(n)}</li>`).join('')}
              </ul>
            </div>`
          : ''
      }
    </section>
  `;

  // Determine interactive targeting mode
  const canActNight = mv.phase === 'night' && mv.alive && !paused && mv.can_act;
  const canMafiaVote = mv.phase === 'night' && mv.alive && !paused && mv.can_mafia_vote;
  const canDayVote = mv.phase === 'voting' && mv.alive && !paused;

  // Center column: Phase banner, Reports, Action bar, Player Grid
  const centerHtml = `
    <section class="panel col-center ${ctx.mobileTab === 'game' ? 'is-mobile-active' : ''}">
      ${
        paused
          ? `<div class="banner banner-warn"><strong>${escapeHtml(formatPaused(paused))}</strong></div>`
          : `<div class="phase-banner">
              <div class="phase-banner-title">${escapeHtml(phaseTitle(mv))}</div>
              <div class="phase-banner-desc">
                ${
                  mv.phase === 'night'
                    ? mv.alive
                      ? escapeHtml(mv.action_prompt || 'The town sleeps. Choose your night action if you have one.')
                      : 'You are dead. Watch and use dead chat if enabled.'
                    : mv.phase === 'discussion'
                    ? mv.alive
                      ? `Debate, accuse, and defend (${mv.living_count} alive). Voting follows.`
                      : 'You are dead and cannot speak in public chat.'
                    : mv.alive
                    ? `Vote for a living player or Skip — ${mv.voted_ids.length}/${mv.living_count} voted${mv.your_vote !== undefined ? ' · you voted ✓' : ''}.`
                    : 'You are dead and cannot vote.'
                }
              </div>
            </div>`
      }

      ${
        mv.phase !== 'night' && (mv.morning_report.length > 0 || mv.vote_report)
          ? `<div class="panel-inset report-box">
              ${mv.morning_report.map((l) => `<div class="report-line">${escapeHtml(l)}</div>`).join('')}
              ${mv.vote_report ? `<div class="report-line is-accent">${escapeHtml(mv.vote_report)}</div>` : ''}
            </div>`
          : ''
      }

      ${
        mv.log.length > 0
          ? `<div class="panel-inset mafia-events-box">
              <div class="eyebrow">LATEST EVENTS</div>
              <div class="mafia-events-list">
                ${mv.log
                  .slice(-4)
                  .reverse()
                  .map(
                    (entry) => `
                    <div class="log-entry tag-${escapeHtml(entry.tag)}">
                      <span class="log-day">D${entry.day}</span>
                      <span>${escapeHtml(entry.text)}</span>
                    </div>
                  `
                  )
                  .join('')}
              </div>
            </div>`
          : ''
      }

      <div class="mafia-controls-bar">
        ${
          mv.phase === 'discussion' && mv.can_skip_discussion && isHost && !paused
            ? `<button type="button" class="btn btn-secondary" data-action="skip-discussion">Skip to Voting</button>`
            : ''
        }
        ${
          canDayVote && mv.can_skip_vote
            ? `<button type="button" class="btn ${mv.your_vote === null ? 'btn-secondary' : 'btn-warn'}" data-action="day-vote-skip">
                Skip Vote
              </button>`
            : ''
        }
        ${
          canActNight && mv.allow_no_action
            ? `<button type="button" class="btn ${mv.your_night_target === null && !mv.your_ignite ? 'btn-secondary' : 'btn-ghost'}" data-action="night-none">
                No Action
              </button>`
            : ''
        }
        ${
          canActNight && mv.can_ignite
            ? `<button type="button" class="btn ${mv.your_ignite ? 'btn-bad' : 'btn-warn'}" data-action="night-ignite">
                ${mv.your_ignite ? 'Igniting Tonight ✓' : 'Ignite Doused'}
              </button>`
            : ''
        }
      </div>

      <div class="mafia-player-grid">
        ${mv.players
          .map((mp) => {
            const pv = playerOf(snap.players, mp.id);
            const isYou = mp.id === snap.you;
            const isNightTarget = canActNight && mv.allowed_targets.includes(mp.id);
            const isMafiaTarget = canMafiaVote && mv.allowed_mafia_targets.includes(mp.id);
            const isDayTarget = canDayVote && mv.voting_allowed.includes(mp.id);

            const selectedNight = mv.your_night_target === mp.id;
            const selectedMafia = mv.your_mafia_vote === mp.id;
            const selectedDay = mv.your_vote === mp.id;

            const rName = mp.role ? ROLE_META[mp.role]?.name ?? mp.role : null;
            const hasVoted = mv.voted_ids.includes(mp.id);

            return `
              <div class="mafia-card ${mp.alive ? '' : 'is-dead'} ${isYou ? 'is-you' : ''} ${selectedNight || selectedMafia || selectedDay ? 'is-targeted' : ''}">
                <div class="mafia-card-top">
                  ${pv ? avatarSvg(pv.avatar, 36) : ''}
                  <div class="mafia-card-meta">
                    <div class="mafia-card-name">
                      ${escapeHtml(playerName(snap.players, mp.id))}
                      ${isYou ? '<span class="badge badge-accent">You</span>' : ''}
                    </div>
                    <div class="mafia-card-tags">
                      ${!mp.alive ? '<span class="badge badge-bad">Dead</span>' : ''}
                      ${mp.mayor ? '<span class="badge badge-warn">Mayor (2x)</span>' : ''}
                      ${mp.is_teammate ? '<span class="badge badge-bad">Mafia</span>' : ''}
                      ${rName ? `<span class="badge badge-muted">${escapeHtml(rName)}</span>` : ''}
                      ${mp.doused ? '<span class="badge badge-warn">Doused</span>' : ''}
                      ${mp.is_exec_target ? '<span class="badge badge-warn">Target</span>' : ''}
                      ${mv.phase === 'voting' && mp.alive && hasVoted ? '<span class="badge badge-cyan">Voted</span>' : ''}
                      ${mp.votes != null && mp.votes > 0 ? `<span class="badge badge-warn">${mp.votes} vote${mp.votes === 1 ? '' : 's'}</span>` : ''}
                    </div>
                  </div>
                </div>

                <div class="mafia-card-actions">
                  ${
                    isNightTarget
                      ? `<button type="button" class="btn ${selectedNight ? 'btn-primary' : 'btn-secondary'} btn-sm" data-action="night-target" data-target-id="${mp.id}">
                          ${selectedNight ? 'Selected ✓' : escapeHtml(mv.action_kind || 'Target')}
                        </button>`
                      : ''
                  }
                  ${
                    isMafiaTarget
                      ? `<button type="button" class="btn ${selectedMafia ? 'btn-bad' : 'btn-secondary'} btn-sm" data-action="mafia-vote" data-target-id="${mp.id}">
                          ${selectedMafia ? 'Kill Vote ✓' : 'Mafia Kill'}
                        </button>`
                      : ''
                  }
                  ${
                    isDayTarget
                      ? `<button type="button" class="btn ${selectedDay ? 'btn-warn' : 'btn-secondary'} btn-sm" data-action="day-vote" data-target-id="${mp.id}">
                          ${selectedDay ? 'Voted ✓' : 'Vote'}
                        </button>`
                      : ''
                  }
                </div>
              </div>
            `;
          })
          .join('')}
      </div>
    </section>
  `;

  // Right column: Chat tabs + Log
  const availableTabs: { id: MafiaUiContext['sideTab']; label: string }[] = [{ id: 'public', label: 'Public' }];
  if (mv.can_side_chat_mafia) availableTabs.push({ id: 'mafia', label: 'Mafia' });
  if (mv.can_side_chat_dead) availableTabs.push({ id: 'dead', label: 'Dead' });
  if (mv.can_side_chat_seance) availableTabs.push({ id: 'seance', label: 'Séance' });
  availableTabs.push({ id: 'log', label: 'Log' });

  const activeTab = availableTabs.some((t) => t.id === ctx.sideTab) ? ctx.sideTab : 'public';

  let tabBodyHtml = '';
  if (activeTab === 'log') {
    tabBodyHtml = `
      <div class="log-list">
        ${
          mv.log.length === 0
            ? `<div class="chat-empty">No events recorded yet.</div>`
            : mv.log
                .map(
                  (entry) => `
                  <div class="log-entry tag-${escapeHtml(entry.tag)}">
                    <span class="log-day">D${entry.day}</span>
                    <span>${escapeHtml(entry.text)}</span>
                  </div>
                `
                )
                .join('')
        }
      </div>
    `;
  } else {
    let msgs: ChatMsg[] = mv.chat;
    let canSend = mv.chat_allowed && !paused;
    let placeholder = mv.chat_allowed ? 'Say something to the town…' : 'Public chat closed at night';
    if (activeTab === 'mafia') {
      msgs = mv.mafia_chat;
      canSend = mv.can_side_chat_mafia && !paused;
      placeholder = 'Mafia private chat…';
    } else if (activeTab === 'dead') {
      msgs = mv.dead_chat;
      canSend = mv.can_side_chat_dead && !paused;
      placeholder = 'Dead chat…';
    } else if (activeTab === 'seance') {
      msgs = mv.seance_chat;
      canSend = mv.can_side_chat_seance && !paused;
      placeholder = 'Séance chat…';
    }

    tabBodyHtml = renderChatBoxHtml({
      idPrefix: 'mafia-chat',
      msgs,
      youId: snap.you,
      canSend,
      placeholder,
      maxLen: 240,
    });
  }

  const chatHtml = `
    <section class="panel col-chat ${ctx.mobileTab === 'chat' ? 'is-mobile-active' : ''} ${ctx.drawerOpen ? 'is-drawer-open' : ''}">
      <div class="side-tabs">
        ${availableTabs
          .map(
            (t) => `
            <button type="button" class="side-tab-btn ${activeTab === t.id ? 'is-active' : ''}" data-side-tab="${t.id}">
              ${escapeHtml(t.label)}
            </button>
          `
          )
          .join('')}
      </div>
      ${tabBodyHtml}
    </section>
  `;

  root.innerHTML = `
    <div class="app-shell">
      ${topbar}
      <main class="three-col-layout">
        ${leftHtml}
        ${centerHtml}
        ${chatHtml}
      </main>
      ${ctx.drawerOpen ? `<div class="drawer-backdrop" data-action="close-drawer"></div>` : ''}
      <nav class="mobile-tabs" aria-label="Mafia sections">
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'game' ? 'is-active' : ''}" data-mobile-tab="game">Board</button>
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'players' ? 'is-active' : ''}" data-mobile-tab="players">Role &amp; Notes</button>
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'chat' ? 'is-active' : ''}" data-mobile-tab="chat">Chat &amp; Log</button>
      </nav>
    </div>
  `;

  scrollChatToBottom(root.querySelector('#mafia-chat-list'));

  // Bind events
  root.querySelector('[data-action="share-link"]')?.addEventListener('click', ctx.onShareLink);
  root.querySelector('[data-action="leave-room"]')?.addEventListener('click', ctx.onLeave);
  root.querySelector('[data-action="toggle-drawer"]')?.addEventListener('click', ctx.onToggleDrawer);
  root.querySelector('[data-action="close-drawer"]')?.addEventListener('click', ctx.onToggleDrawer);
  root.querySelector('[data-action="toggle-pause"]')?.addEventListener('click', () => ctx.send({ t: 'pause', paused: !paused }));

  root.querySelectorAll<HTMLElement>('[data-mobile-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const tab = btn.dataset.mobileTab as MobileTab;
      if (tab) ctx.onMobileTab(tab);
    });
  });

  root.querySelectorAll<HTMLElement>('[data-side-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const tab = btn.dataset.sideTab as MafiaUiContext['sideTab'];
      if (tab) ctx.onSideTab(tab);
    });
  });

  root.querySelector('[data-action="skip-discussion"]')?.addEventListener('click', () => ctx.send({ t: 'skip_discussion' }));
  root.querySelector('[data-action="day-vote-skip"]')?.addEventListener('click', () => ctx.send({ t: 'day_vote', target: null }));
  root.querySelector('[data-action="night-none"]')?.addEventListener('click', () => ctx.send({ t: 'night_action', target: null, value: null }));
  root.querySelector('[data-action="night-ignite"]')?.addEventListener('click', () => ctx.send({ t: 'night_action', target: null, value: 'ignite' }));

  root.querySelectorAll<HTMLElement>('[data-action="night-target"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = Number(btn.dataset.targetId);
      ctx.send({ t: 'night_action', target: id, value: null });
    });
  });
  root.querySelectorAll<HTMLElement>('[data-action="mafia-vote"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = Number(btn.dataset.targetId);
      ctx.send({ t: 'mafia_vote', target: id });
    });
  });
  root.querySelectorAll<HTMLElement>('[data-action="day-vote"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = Number(btn.dataset.targetId);
      ctx.send({ t: 'day_vote', target: id });
    });
  });

  root.querySelector<HTMLFormElement>('[data-chat-form="mafia-chat"]')?.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const inp = root.querySelector<HTMLInputElement>('#mafia-chat-input');
    const text = inp?.value.trim() ?? '';
    if (!text) return;
    if (activeTab === 'public') {
      ctx.send({ t: 'chat', text });
    } else if (activeTab === 'mafia' || activeTab === 'dead' || activeTab === 'seance') {
      ctx.send({ t: 'side_chat', channel: activeTab, text });
    }
    if (inp) inp.value = '';
  });
}
