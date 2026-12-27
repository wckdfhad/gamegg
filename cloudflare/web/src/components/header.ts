import { avatarSvg, logoSvg } from '../avatar';
import type { PlayerView } from '../protocol';
import { isMuted } from '../sound';
import { escapeHtml, fmtTime } from '../utils';

export interface TopBarOptions {
  code: string;
  title: string;
  subtitle: string;
  me?: PlayerView;
  isHost: boolean;
  showTimer?: boolean;
  remainingMs?: number;
  timerFraction?: number;
  paused?: string | null;
  canPause?: boolean;
  showDrawerToggle?: boolean;
  drawerOpen?: boolean;
}

export function renderTopBarHtml(opts: TopBarOptions): string {
  const paused = opts.paused != null;
  const frac = Math.max(0, Math.min(1, opts.timerFraction ?? 1));
  const timerWarn = frac < 0.2 ? 'is-low' : '';

  return `
    <header class="topbar">
      <div class="topbar-left">
        <div class="topbar-logo">${logoSvg(32)}</div>
        <div class="topbar-titles">
          <div class="topbar-title">${escapeHtml(opts.title)}</div>
          <div class="topbar-sub">${escapeHtml(opts.subtitle)}</div>
        </div>
      </div>

      <div class="topbar-right">
        ${
          opts.me
            ? `<div class="topbar-me hide-mobile">
                <span class="topbar-me-name">${escapeHtml(opts.me.name)}</span>
                <span class="topbar-me-av">${avatarSvg(opts.me.avatar, 30)}</span>
              </div>`
            : ''
        }

        <button class="btn btn-pill topbar-mute" data-action="toggle-mute" title="${isMuted() ? 'Unmute sounds' : 'Mute sounds'}" aria-label="${isMuted() ? 'Unmute sounds' : 'Mute sounds'}">
          ${isMuted() ? '🔇' : '🔊'}
        </button>

        <button class="btn btn-pill topbar-share" data-action="share-link" title="Share or copy invite link">
          <span class="hide-mobile">Share link</span>
          <span class="show-mobile-only">Share</span>
        </button>

        <div class="room-pill" title="Room code">
          <span class="hide-mobile">Room </span><strong>${escapeHtml(opts.code)}</strong>
        </div>

        ${
          opts.showTimer
            ? `<div class="timer-pill ${paused ? 'is-paused' : ''} ${timerWarn}" id="topbar-timer">
                <div class="timer-row">
                  <span class="timer-clock" id="topbar-timer-text">${fmtTime(opts.remainingMs ?? 0)}</span>
                  ${paused ? `<span class="timer-paused-badge">PAUSED</span>` : ''}
                </div>
                <div class="timer-bar"><div class="timer-bar-fill" id="topbar-timer-bar" style="width:${Math.round(frac * 100)}%"></div></div>
              </div>`
            : ''
        }

        ${
          opts.canPause && opts.isHost
            ? `<button class="btn ${paused ? 'btn-good' : 'btn-secondary'} topbar-pause" data-action="toggle-pause">
                ${paused ? 'Resume' : 'Pause'}
              </button>`
            : ''
        }

        ${
          opts.showDrawerToggle
            ? `<button class="btn btn-secondary tablet-only-btn" data-action="toggle-drawer" aria-expanded="${opts.drawerOpen ? 'true' : 'false'}">
                ${opts.drawerOpen ? 'Close Panel' : 'Players & Chat'}
              </button>`
            : ''
        }

        <button class="btn btn-danger topbar-leave" data-action="leave-room">Leave</button>
      </div>
    </header>
  `;
}
