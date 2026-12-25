import { avatarSvg } from '../avatar';
import { attachInteractiveCanvas, type DrawToolState, type InteractiveCanvasHandle } from '../canvas';
import { renderChatBoxHtml, scrollChatToBottom } from '../components/chat';
import { renderDrawToolbarHtml } from '../components/draw_toolbar';
import { renderTopBarHtml } from '../components/header';
import type { C2S, DrawView, Snapshot } from '../protocol';
import { escapeHtml, formatPaused, playerName, playerOf } from '../utils';
import type { MobileTab } from './lobby';

export interface DrawUiContext {
  mobileTab: MobileTab;
  drawerOpen: boolean;
  tool: DrawToolState;
  remainingMs: number;
  timerFraction: number;
  onMobileTab: (tab: MobileTab) => void;
  onToggleDrawer: () => void;
  onToolChange: (tool: DrawToolState) => void;
  onShareLink: () => void;
  onLeave: () => void;
  send: (msg: C2S) => void;
}

function phaseTitle(dv: DrawView): string {
  switch (dv.phase) {
    case 'choosing':
      return 'Choosing a word';
    case 'drawing':
      return `Round ${dv.round} · Drawing`;
    case 'round_end':
      return 'Round over';
    case 'ended':
      return 'Game over';
    default:
      return `Round ${dv.round}`;
  }
}

export function renderDrawScreen(
  root: HTMLElement,
  snap: Snapshot,
  dv: DrawView,
  ctx: DrawUiContext
): { destroy: () => void; canvas: InteractiveCanvasHandle | null } {
  const isHost = snap.host === snap.you;
  const me = playerOf(snap.players, snap.you);
  const paused = dv.paused;
  const drawerName = dv.drawer != null ? playerName(snap.players, dv.drawer) : 'Someone';
  const canDraw = dv.can_draw && !paused;

  const topbar = renderTopBarHtml({
    code: snap.code,
    title: dv.phase === 'ended' ? 'Draw & Guess · Results' : `Draw & Guess · ${phaseTitle(dv)}`,
    subtitle: `Room ${snap.code} · Turn ${Math.max(1, dv.turn)} of ${Math.max(1, dv.total_turns)} · Round ${Math.max(1, dv.round)} of ${Math.max(1, dv.total_rounds)}`,
    me,
    isHost,
    showTimer: dv.phase !== 'ended',
    remainingMs: ctx.remainingMs,
    timerFraction: ctx.timerFraction,
    paused,
    canPause: isHost && dv.phase !== 'ended',
    showDrawerToggle: true,
    drawerOpen: ctx.drawerOpen,
  });

  const wordShow = dv.word ? dv.word.toUpperCase() : dv.word_hint || '— — —';
  const gainsMap = new Map<number, number>(dv.round_gains);

  // Left column: Secret word + Scores
  const leftHtml = `
    <section class="panel col-players ${ctx.mobileTab === 'players' ? 'is-mobile-active' : ''}">
      <div class="panel-inset word-card">
        <div class="eyebrow">SECRET WORD</div>
        <div class="word-display">${escapeHtml(wordShow)}</div>
        <div class="word-sub">
          ${
            dv.phase === 'choosing'
              ? `${escapeHtml(drawerName)} is choosing a word…`
              : dv.phase === 'drawing'
              ? dv.you_are_drawer
                ? "You are drawing — don't say the word!"
                : dv.you_guessed
                ? 'You guessed it! Chat with the others.'
                : `${escapeHtml(drawerName)} is drawing · ${dv.word_len} letters`
              : dv.phase === 'round_end'
              ? `The word was "${escapeHtml(dv.last_word ?? dv.word ?? '')}"`
              : 'Final scores'
          }
        </div>
      </div>

      <div class="panel-head" style="margin-top:12px">
        <h3>Scores</h3>
        <span class="muted-count">LIVE</span>
      </div>
      <div class="player-list">
        ${dv.scores
          .map(([id, score], idx) => {
            const p = playerOf(snap.players, id);
            const isYou = id === snap.you;
            const isDrawer = dv.drawer === id;
            const gain = gainsMap.get(id);
            let note = '';
            if (isDrawer && dv.phase === 'drawing') note = 'drawing';
            else if (dv.you_guessed && dv.guessed.includes(id) && !isDrawer) note = 'guessed';
            if (dv.phase === 'round_end' && gain && gain > 0) note = `+${gain}`;

            return `
              <div class="player-row ${isYou ? 'is-you' : ''}">
                <span class="score-rank">#${idx + 1}</span>
                <div class="player-av">${p ? avatarSvg(p.avatar, 34) : ''}</div>
                <div class="player-info">
                  <div class="player-name">${escapeHtml(playerName(snap.players, id))}</div>
                  ${note ? `<div class="score-note ${note.startsWith('+') ? 'is-good' : 'is-cyan'}">${escapeHtml(note)}</div>` : ''}
                </div>
                <div class="score-val">${score}</div>
              </div>
            `;
          })
          .join('')}
      </div>
    </section>
  `;

  // Center column: Status + Canvas + Toolbar + Guesses/Chat
  const canChat = !paused && dv.phase !== 'ended';
  const bannerWord =
    dv.phase === 'drawing'
      ? dv.you_are_drawer
        ? (dv.word ?? '').toUpperCase()
        : dv.word_hint
        ? `${dv.word_hint} (${dv.word_len})`
        : ''
      : '';

  const centerHtml = `
    <section class="panel col-center draw-center ${ctx.mobileTab === 'game' ? 'is-mobile-active' : ''}">
      <div class="phase-banner is-compact">
        <div class="phase-banner-title">${escapeHtml(phaseTitle(dv))}</div>
        <div class="phase-banner-desc">
          ${
            paused
              ? escapeHtml(formatPaused(paused))
              : dv.phase === 'choosing'
              ? dv.you_are_drawer
                ? 'Pick one of the 3 words below to start drawing!'
                : `${escapeHtml(drawerName)} is picking one of three words…`
              : dv.phase === 'drawing'
              ? dv.you_are_drawer
                ? `You are drawing — ${dv.guessed.length}/${Math.max(1, snap.players.length - 1)} guessed`
                : `${escapeHtml(drawerName)} is drawing — ${dv.guessed.length}/${Math.max(1, snap.players.length - 1)} guessed${dv.you_guessed ? ' (you got it ✓)' : ''}`
              : dv.phase === 'round_end'
              ? `The word was "${escapeHtml((dv.last_word ?? dv.word ?? '').toUpperCase())}" · Next turn starts soon.`
              : 'Game over — host can press Play Again.'
          }
        </div>
        ${bannerWord ? `<div class="phase-banner-word">${escapeHtml(bannerWord)}</div>` : ''}
      </div>

      <div class="canvas-stage">
        <canvas id="draw-canvas" class="draw-canvas" style="touch-action:none"></canvas>
        ${
          dv.phase === 'choosing'
            ? `<div class="canvas-overlay">
                ${
                  dv.you_are_drawer && dv.choices.length > 0
                    ? `<div class="word-picker-card">
                        <div class="eyebrow">CHOOSE A WORD TO DRAW</div>
                        <div class="word-choices">
                          ${dv.choices
                            .map(
                              (w, idx) => `
                              <button type="button" class="btn btn-primary btn-lg" data-action="choose-word" data-word-idx="${idx}">
                                ${escapeHtml(w.toUpperCase())}
                              </button>
                            `
                            )
                            .join('')}
                        </div>
                      </div>`
                    : `<div class="canvas-wait-pill">Waiting for ${escapeHtml(drawerName)} to choose a word…</div>`
                }
              </div>`
            : ''
        }
      </div>

      ${canDraw ? renderDrawToolbarHtml(ctx.tool, true, dv.strokes.length > 0) : ''}

      <div class="draw-chat-wrap">
        <div class="panel-head">
          <h3>Guesses &amp; chat</h3>
          <span class="muted-count">
            ${
              dv.can_guess
                ? 'Type your guess below!'
                : dv.you_are_drawer
                ? 'You are the drawer'
                : dv.you_guessed
                ? 'You guessed it!'
                : ''
            }
          </span>
        </div>
        ${renderChatBoxHtml({
          idPrefix: 'draw-chat',
          msgs: dv.chat,
          youId: snap.you,
          canSend: canChat,
          placeholder: dv.can_guess ? 'Type your guess…' : 'Say something…',
          sendLabel: dv.can_guess ? 'Guess' : 'Send',
          maxLen: 160,
        })}
      </div>
    </section>
  `;

  // Right column: Context card (word choices / guessed list / round gains / winner)
  let rightBody = '';
  if (dv.phase === 'choosing') {
    rightBody = dv.you_are_drawer
      ? `<p class="foot-hint">Pick one of the three words on the canvas to start drawing.</p>`
      : `<p class="foot-hint">${escapeHtml(drawerName)} is choosing a word. Get ready to guess!</p>`;
  } else if (dv.phase === 'drawing') {
    if (dv.you_are_drawer) {
      rightBody = `
        <div class="eyebrow">DRAW THIS WORD</div>
        <div class="word-display" style="margin:8px 0 12px">${escapeHtml((dv.word ?? '').toUpperCase())}</div>
        <p class="foot-hint">Use the toolbar under the canvas: colors, thin/thick, eraser, undo, and clear. Everyone sees your strokes live.</p>
      `;
    } else {
      rightBody = `
        <div class="eyebrow">WORD HINT</div>
        <div class="word-display" style="margin:8px 0 10px">${escapeHtml(dv.word_hint)}</div>
        <p class="${dv.you_guessed ? 'text-good' : 'foot-hint'}">
          ${dv.you_guessed ? 'You got it! Hang tight while the others guess.' : 'Type the word in the Guesses & chat box.'}
        </p>
        <div class="eyebrow" style="margin-top:16px">GUESSED (${dv.guessed.length}/${Math.max(0, snap.players.length - 1)})</div>
        <div class="guessed-list">
          ${snap.players
            .filter((p) => p.id !== dv.drawer)
            .map((p) => {
              const got = dv.guessed.includes(p.id);
              return `<div class="guessed-row ${got ? 'is-got' : ''}">
                <span>${escapeHtml(p.name)}</span>
                <span>${got ? '✓ guessed' : '…'}</span>
              </div>`;
            })
            .join('')}
        </div>
      `;
    }
  } else if (dv.phase === 'round_end') {
    const wLast = dv.last_word ?? dv.word ?? '';
    rightBody = `
      <div class="eyebrow">THIS TURN</div>
      <div class="word-display" style="margin:6px 0 12px">${escapeHtml(wLast.toUpperCase())}</div>
      ${
        dv.round_gains.length > 0
          ? `<div class="eyebrow">POINTS EARNED</div>
             <div class="gains-list">
               ${dv.round_gains
                 .map(([id, g]) => `<div class="gain-row"><span>${escapeHtml(playerName(snap.players, id))}</span><span class="${g > 0 ? 'text-good' : 'text-bad'}">${g > 0 ? `+${g}` : g}</span></div>`)
                 .join('')}
             </div>`
          : ''
      }
      <p class="foot-hint" style="margin-top:12px">Next turn starts in a few seconds…</p>
    `;
  } else {
    const winner = dv.scores[0];
    rightBody = `
      ${
        winner
          ? `<div class="eyebrow">WINNER</div>
             <div class="winner-name">${escapeHtml(playerName(snap.players, winner[0]))}</div>
             <div class="winner-pts">${winner[1]} points</div>`
          : ''
      }
      ${
        isHost
          ? `<button type="button" class="btn btn-primary btn-lg btn-full" data-action="play-again" style="margin-top:16px">Play Again</button>`
          : `<p class="foot-hint" style="margin-top:14px">Waiting for the host to start another round…</p>`
      }
    `;
  }

  const rightHtml = `
    <section class="panel col-chat ${ctx.mobileTab === 'chat' ? 'is-mobile-active' : ''} ${ctx.drawerOpen ? 'is-drawer-open' : ''}">
      <div class="panel-head">
        <h3>${dv.phase === 'ended' ? 'Final Results' : dv.phase === 'round_end' ? 'Round Scores' : dv.you_are_drawer ? 'Your Canvas' : 'Your Guess'}</h3>
      </div>
      <div class="right-info-body">${rightBody}</div>
    </section>
  `;

  root.innerHTML = `
    <div class="app-shell">
      ${topbar}
      <main class="three-col-layout">
        ${leftHtml}
        ${centerHtml}
        ${rightHtml}
      </main>
      ${ctx.drawerOpen ? `<div class="drawer-backdrop" data-action="close-drawer"></div>` : ''}
      <nav class="mobile-tabs" aria-label="Draw sections">
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'game' ? 'is-active' : ''}" data-mobile-tab="game">Canvas &amp; Guess</button>
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'players' ? 'is-active' : ''}" data-mobile-tab="players">Scores</button>
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'chat' ? 'is-active' : ''}" data-mobile-tab="chat">Info</button>
      </nav>
    </div>
  `;

  scrollChatToBottom(root.querySelector('#draw-chat-list'));

  let canvasHandle: InteractiveCanvasHandle | null = null;
  const canvasEl = root.querySelector<HTMLCanvasElement>('#draw-canvas');
  if (canvasEl) {
    canvasHandle = attachInteractiveCanvas(
      canvasEl,
      () => ctx.tool,
      (stroke) => ctx.send({ t: 'stroke', stroke })
    );
    canvasHandle.update(dv.strokes, canDraw);
  }

  // Bind events
  root.querySelector('[data-action="share-link"]')?.addEventListener('click', ctx.onShareLink);
  root.querySelector('[data-action="leave-room"]')?.addEventListener('click', ctx.onLeave);
  root.querySelector('[data-action="toggle-drawer"]')?.addEventListener('click', ctx.onToggleDrawer);
  root.querySelector('[data-action="close-drawer"]')?.addEventListener('click', ctx.onToggleDrawer);
  root.querySelector('[data-action="toggle-pause"]')?.addEventListener('click', () => ctx.send({ t: 'pause', paused: !paused }));
  root.querySelector('[data-action="play-again"]')?.addEventListener('click', () => ctx.send({ t: 'play_again' }));

  root.querySelectorAll<HTMLElement>('[data-mobile-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const tab = btn.dataset.mobileTab as MobileTab;
      if (tab) ctx.onMobileTab(tab);
    });
  });

  root.querySelectorAll<HTMLElement>('[data-action="choose-word"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const index = Number(btn.dataset.wordIdx);
      ctx.send({ t: 'choose_word', index });
    });
  });

  root.querySelector('[data-action="tool-pen"]')?.addEventListener('click', () => {
    ctx.onToolChange({ ...ctx.tool, eraser: false, bucket: false });
  });
  root.querySelector('[data-action="tool-bucket"]')?.addEventListener('click', () => {
    ctx.onToolChange({ ...ctx.tool, eraser: false, bucket: true });
  });
  root.querySelectorAll<HTMLElement>('[data-action="tool-color"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      ctx.onToolChange({ ...ctx.tool, color: Number(btn.dataset.color), customHex: null, eraser: false });
    });
  });
  root.querySelector<HTMLInputElement>('[data-action="tool-custom-color"]')?.addEventListener('change', (ev) => {
    const hex = (ev.target as HTMLInputElement).value;
    ctx.onToolChange({ ...ctx.tool, customHex: hex, eraser: false });
  });
  root.querySelectorAll<HTMLElement>('[data-action="tool-size"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      ctx.onToolChange({ ...ctx.tool, size: Number(btn.dataset.size), eraser: false });
    });
  });
  root.querySelector('[data-action="tool-eraser"]')?.addEventListener('click', () => {
    ctx.onToolChange({ ...ctx.tool, eraser: !ctx.tool.eraser, bucket: false });
  });
  root.querySelector('[data-action="canvas-undo"]')?.addEventListener('click', () => ctx.send({ t: 'undo_stroke' }));
  root.querySelector('[data-action="canvas-redo"]')?.addEventListener('click', () => ctx.send({ t: 'redo_stroke' }));
  root.querySelector('[data-action="canvas-clear"]')?.addEventListener('click', () => ctx.send({ t: 'clear_canvas' }));

  root.querySelector<HTMLFormElement>('[data-chat-form="draw-chat"]')?.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const inp = root.querySelector<HTMLInputElement>('#draw-chat-input');
    const text = inp?.value.trim() ?? '';
    if (text) {
      ctx.send({ t: 'chat', text });
      if (inp) inp.value = '';
    }
  });

  return {
    destroy: () => {
      canvasHandle?.destroy();
    },
    canvas: canvasHandle,
  };
}
