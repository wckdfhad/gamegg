import { avatarSvg } from '../avatar';
import {
  attachInteractiveCanvas,
  renderStrokesToCanvas,
  type DrawToolState,
  type InteractiveCanvasHandle,
} from '../canvas';
import { renderDrawToolbarHtml } from '../components/draw_toolbar';
import { renderTopBarHtml } from '../components/header';
import type { C2S, PhoneView, Snapshot, Stroke } from '../protocol';
import { escapeHtml, formatPaused, playerName, playerOf } from '../utils';
import type { MobileTab } from './lobby';

export interface PhoneUiContext {
  mobileTab: MobileTab;
  drawerOpen: boolean;
  tool: DrawToolState;
  localStrokes: Stroke[];
  textDraft: string;
  remainingMs: number;
  timerFraction: number;
  onMobileTab: (tab: MobileTab) => void;
  onToggleDrawer: () => void;
  onToolChange: (tool: DrawToolState) => void;
  onLocalStroke: (stroke: Stroke) => void;
  onUndoLocal: () => void;
  onRedoLocal: () => void;
  onClearLocal: () => void;
  onTextDraft: (text: string) => void;
  onShareLink: () => void;
  onLeave: () => void;
  send: (msg: C2S) => void;
}

function stepKind(step: number): 'prompt' | 'draw' | 'describe' {
  if (step === 0) return 'prompt';
  return step % 2 === 1 ? 'draw' : 'describe';
}

function stepLabel(step: number): string {
  switch (stepKind(step)) {
    case 'prompt':
      return 'Write a prompt';
    case 'draw':
      return 'Draw it';
    case 'describe':
      return 'Describe it';
  }
}

function phaseTitle(pv: PhoneView): string {
  switch (pv.phase) {
    case 'prompt':
      return 'Write a prompt';
    case 'draw':
      return 'Draw it!';
    case 'describe':
      return 'Describe the drawing';
    case 'reveal':
      return 'The big reveal';
    default:
      return 'Game over';
  }
}

export function renderPhoneScreen(
  root: HTMLElement,
  snap: Snapshot,
  pv: PhoneView,
  ctx: PhoneUiContext
): () => void {
  const isHost = snap.host === snap.you;
  const me = playerOf(snap.players, snap.you);
  const paused = pv.paused;
  const inSteps = pv.phase === 'prompt' || pv.phase === 'draw' || pv.phase === 'describe';
  const nChains = pv.chains.length;
  const ci = nChains === 0 ? 0 : Math.min(pv.reveal_index, nChains - 1);

  const subtitle =
    pv.phase === 'reveal' || pv.phase === 'ended'
      ? `Cycle ${Math.max(1, pv.cycle)} of ${Math.max(1, pv.rounds)} · ${nChains} chain${nChains === 1 ? '' : 's'}`
      : `Step ${pv.step + 1} of ${Math.max(1, pv.total_steps)} · Cycle ${Math.max(1, pv.cycle)} of ${Math.max(1, pv.rounds)}`;

  const topbar = renderTopBarHtml({
    code: snap.code,
    title: `Telephone · ${phaseTitle(pv)}`,
    subtitle,
    me,
    isHost,
    showTimer: inSteps,
    remainingMs: ctx.remainingMs,
    timerFraction: ctx.timerFraction,
    paused,
    canPause: isHost && inSteps,
    showDrawerToggle: true,
    drawerOpen: ctx.drawerOpen,
  });

  // Left column: The Chain stepper
  const stepsHtml = Array.from({ length: pv.total_steps }, (_, i) => {
    const done = !inSteps || i < pv.step;
    const current = inSteps && i === pv.step;
    return `
      <div class="chain-step ${current ? 'is-current' : done ? 'is-done' : ''}">
        <span class="chain-dot">${done ? '✓' : i + 1}</span>
        <div>
          <div class="chain-step-title">${escapeHtml(stepLabel(i))}</div>
          <div class="chain-step-sub">${
            stepKind(i) === 'prompt'
              ? 'a starting idea'
              : stepKind(i) === 'draw'
              ? 'turn words into doodles'
              : 'turn doodles into words'
          }</div>
        </div>
      </div>
    `;
  }).join('');

  const leftHtml = `
    <section class="panel col-players ${ctx.mobileTab === 'players' ? 'is-mobile-active' : ''}">
      <div class="panel-head">
        <h3>THE CHAIN</h3>
        <span class="muted-count">CYCLE ${Math.max(1, pv.cycle)}/${Math.max(1, pv.rounds)}</span>
      </div>
      <div class="chain-steps">${stepsHtml}</div>
      <div class="panel-inset info-card" style="margin-top:auto">
        <div class="eyebrow">HOW IT WORKS</div>
        <p class="foot-hint" style="margin-top:6px">
          ${
            pv.phase === 'prompt'
              ? 'Everyone writes a prompt. Each prompt travels around the room, turning into a drawing, then a description…'
              : pv.phase === 'draw'
              ? "Read the prompt you received and draw it. Don't write the answer on the canvas!"
              : pv.phase === 'describe'
              ? 'Describe what you see in one clear sentence. The next player will draw from your words.'
              : 'Each chain is shown from its first prompt to its last twist.'
          }
        </p>
      </div>
    </section>
  `;

  // Center column
  let centerBody = '';
  if (pv.phase === 'prompt' || pv.phase === 'describe') {
    const isPrompt = pv.phase === 'prompt';
    centerBody = `
      <div class="phase-banner is-compact">
        <div class="phase-banner-title">${isPrompt ? 'Write a starting prompt' : 'Describe this drawing'}</div>
        <div class="phase-banner-desc">
          ${
            pv.you_submitted
              ? 'Submitted! You can still edit before the timer ends.'
              : isPrompt
              ? 'Give the next player something fun or absurd to draw.'
              : 'Write a short, clear description of what you see.'
          }
        </div>
      </div>

      ${
        !isPrompt
          ? `<div class="canvas-stage is-readonly"><canvas id="phone-view-canvas" class="draw-canvas"></canvas></div>`
          : ''
      }

      <form class="phone-text-form" id="phone-text-form">
        <input
          type="text"
          id="phone-text-input"
          class="input"
          maxlength="120"
          placeholder="${isPrompt ? 'e.g. A penguin riding a skateboard on Mars' : 'What do you see?'}"
          value="${escapeHtml(ctx.textDraft)}"
          ${paused ? 'disabled' : ''}
        />
        <div class="phone-submit-row">
          <button type="submit" class="btn ${pv.you_submitted ? 'btn-good' : 'btn-primary'} btn-lg" ${paused ? 'disabled' : ''}>
            ${pv.you_submitted ? 'Submitted ✓ (Update)' : 'Submit'}
          </button>
        </div>
      </form>
    `;
  } else if (pv.phase === 'draw') {
    const canDraw = !paused;
    centerBody = `
      <div class="phase-banner is-compact">
        <div class="phase-banner-title">Draw: "${escapeHtml(pv.prompt_text ?? '…')}"</div>
        <div class="phase-banner-desc">
          ${pv.you_submitted ? 'Marked done! You can keep tweaking until everyone finishes.' : 'Draw the prompt below, then press Done when finished.'}
          (${pv.submitted.length}/${Math.max(1, snap.players.length)} ready)
        </div>
      </div>

      <div class="canvas-stage">
        <canvas id="phone-draw-canvas" class="draw-canvas" style="touch-action:none"></canvas>
      </div>

      ${canDraw ? renderDrawToolbarHtml(ctx.tool, true, ctx.localStrokes.length > 0) : ''}

      <div class="phone-submit-row">
        <button type="button" class="btn ${pv.you_submitted ? 'btn-good' : 'btn-primary'} btn-lg" data-action="phone-done" ${paused ? 'disabled' : ''}>
          ${pv.you_submitted ? 'Done ✓' : "I'm Done Drawing"}
        </button>
      </div>
    `;
  } else {
    // Reveal / Ended
    const chain = pv.chains[ci];
    centerBody = chain
      ? `
        <div class="phase-banner is-compact">
          <div class="phase-banner-title">Chain ${ci + 1} of ${nChains}</div>
          <div class="phase-banner-desc">Started by ${escapeHtml(playerName(snap.players, chain.starter))} · ${chain.items.length} items</div>
        </div>
        <div class="chain-reveal-list">
          ${chain.items
            .map((it, idx) => {
              const badge =
                it.kind === 'prompt'
                  ? `<span class="badge badge-accent">PROMPT ${idx + 1}</span>`
                  : it.kind === 'draw'
                  ? `<span class="badge badge-cyan">DRAWING ${idx + 1}</span>`
                  : `<span class="badge badge-warn">DESCRIPTION ${idx + 1}</span>`;
              return `
                <div class="chain-item panel-inset">
                  <div class="chain-item-head">
                    ${badge}
                    <span class="chain-item-author">by ${escapeHtml(playerName(snap.players, it.author))}</span>
                  </div>
                  ${
                    it.kind === 'draw'
                      ? `<div class="chain-item-canvas-wrap"><canvas class="chain-item-canvas" data-chain-draw-idx="${idx}"></canvas></div>`
                      : `<div class="chain-item-text">${escapeHtml(it.text)}</div>`
                  }
                </div>
              `;
            })
            .join('')}
        </div>
      `
      : `<div class="chat-empty">No chains to show yet.</div>`;
  }

  const centerHtml = `
    <section class="panel col-center ${ctx.mobileTab === 'game' ? 'is-mobile-active' : ''}">
      ${paused ? `<div class="banner banner-warn"><strong>${escapeHtml(formatPaused(paused))}</strong></div>` : ''}
      ${centerBody}
    </section>
  `;

  // Right column: Players status OR Reveal controls
  let rightHtml = '';
  if (inSteps) {
    rightHtml = `
      <section class="panel col-chat ${ctx.mobileTab === 'chat' ? 'is-mobile-active' : ''} ${ctx.drawerOpen ? 'is-drawer-open' : ''}">
        <div class="panel-head">
          <h3>PLAYERS</h3>
          <span class="muted-count">${pv.submitted.length}/${Math.max(1, snap.players.length)} READY</span>
        </div>
        <div class="player-list">
          ${snap.players
            .map((p) => {
              const ready = pv.submitted.includes(p.id);
              const isYou = p.id === snap.you;
              return `
                <div class="player-row ${isYou ? 'is-you' : ''}">
                  <div class="player-av">${avatarSvg(p.avatar, 32)}</div>
                  <div class="player-info">
                    <div class="player-name">${escapeHtml(p.name)} ${isYou ? '(you)' : ''}</div>
                  </div>
                  <span class="badge ${ready ? 'badge-good' : 'badge-muted'}">${ready ? 'Done ✓' : 'Working…'}</span>
                </div>
              `;
            })
            .join('')}
        </div>
      </section>
    `;
  } else {
    rightHtml = `
      <section class="panel col-chat ${ctx.mobileTab === 'chat' ? 'is-mobile-active' : ''} ${ctx.drawerOpen ? 'is-drawer-open' : ''}">
        <div class="panel-head">
          <h3>REVEAL</h3>
          <span class="muted-count">${nChains > 0 ? `${ci + 1}/${nChains}` : ''}</span>
        </div>
        <div class="right-info-body">
          ${
            pv.phase === 'reveal'
              ? `<div class="btn-group" style="width:100%;margin-bottom:10px">
                   <button type="button" class="btn btn-secondary" data-action="reveal-prev" ${isHost && ci > 0 ? '' : 'disabled'}>Previous</button>
                   <button type="button" class="btn btn-primary" data-action="reveal-next" ${isHost && ci + 1 < nChains ? '' : 'disabled'}>Next chain</button>
                 </div>
                 <button type="button" class="btn btn-good btn-full" data-action="reveal-finish" ${isHost ? '' : 'disabled'}>Finish reveal</button>
                 <p class="foot-hint" style="margin-top:12px">
                   ${isHost ? 'Flip through each chain, then Finish reveal when everyone has seen enough.' : 'The host is flipping through the chains…'}
                 </p>`
              : isHost
              ? `<button type="button" class="btn btn-primary btn-lg btn-full" data-action="play-again">Play Again</button>
                 <p class="foot-hint" style="margin-top:12px">Play Again returns everyone to the lobby.</p>`
              : `<p class="foot-hint">Waiting for the host to start another round…</p>`
          }
        </div>
      </section>
    `;
  }

  root.innerHTML = `
    <div class="app-shell">
      ${topbar}
      <main class="three-col-layout">
        ${leftHtml}
        ${centerHtml}
        ${rightHtml}
      </main>
      ${ctx.drawerOpen ? `<div class="drawer-backdrop" data-action="close-drawer"></div>` : ''}
      <nav class="mobile-tabs" aria-label="Telephone sections">
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'game' ? 'is-active' : ''}" data-mobile-tab="game">Workspace</button>
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'players' ? 'is-active' : ''}" data-mobile-tab="players">Chain</button>
        <button type="button" class="mobile-tab ${ctx.mobileTab === 'chat' ? 'is-active' : ''}" data-mobile-tab="chat">${inSteps ? 'Players' : 'Reveal'}</button>
      </nav>
    </div>
  `;

  // Mount canvases
  let canvasHandle: InteractiveCanvasHandle | null = null;
  const drawCanvas = root.querySelector<HTMLCanvasElement>('#phone-draw-canvas');
  if (drawCanvas) {
    canvasHandle = attachInteractiveCanvas(
      drawCanvas,
      () => ctx.tool,
      (stroke) => {
        ctx.onLocalStroke(stroke);
        ctx.send({ t: 'stroke', stroke });
      }
    );
    canvasHandle.update(ctx.localStrokes, !paused);
  }

  const viewCanvas = root.querySelector<HTMLCanvasElement>('#phone-view-canvas');
  if (viewCanvas && pv.received_drawing) {
    renderStrokesToCanvas(viewCanvas, pv.received_drawing);
  }

  if (!inSteps && pv.chains[ci]) {
    root.querySelectorAll<HTMLCanvasElement>('[data-chain-draw-idx]').forEach((el) => {
      const idx = Number(el.dataset.chainDrawIdx);
      const item = pv.chains[ci]?.items[idx];
      if (item) {
        renderStrokesToCanvas(el, item.strokes);
      }
    });
  }

  // Bind events
  root.querySelector('[data-action="share-link"]')?.addEventListener('click', ctx.onShareLink);
  root.querySelector('[data-action="leave-room"]')?.addEventListener('click', ctx.onLeave);
  root.querySelector('[data-action="toggle-drawer"]')?.addEventListener('click', ctx.onToggleDrawer);
  root.querySelector('[data-action="close-drawer"]')?.addEventListener('click', ctx.onToggleDrawer);
  root.querySelector('[data-action="toggle-pause"]')?.addEventListener('click', () => ctx.send({ t: 'pause', paused: !paused }));
  root.querySelector('[data-action="play-again"]')?.addEventListener('click', () => ctx.send({ t: 'play_again' }));
  root.querySelector('[data-action="phone-done"]')?.addEventListener('click', () => ctx.send({ t: 'phone_done' }));
  root.querySelector('[data-action="reveal-prev"]')?.addEventListener('click', () => ctx.send({ t: 'reveal_step', delta: -1 }));
  root.querySelector('[data-action="reveal-next"]')?.addEventListener('click', () => ctx.send({ t: 'reveal_step', delta: 1 }));
  root.querySelector('[data-action="reveal-finish"]')?.addEventListener('click', () => ctx.send({ t: 'reveal_finish' }));

  root.querySelectorAll<HTMLElement>('[data-mobile-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const tab = btn.dataset.mobileTab as MobileTab;
      if (tab) ctx.onMobileTab(tab);
    });
  });

  const textInp = root.querySelector<HTMLInputElement>('#phone-text-input');
  textInp?.addEventListener('input', () => ctx.onTextDraft(textInp.value));
  root.querySelector<HTMLFormElement>('#phone-text-form')?.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const text = (textInp?.value ?? ctx.textDraft).trim();
    if (text) {
      ctx.send({ t: 'phone_text', text });
    }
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
  root.querySelector('[data-action="canvas-undo"]')?.addEventListener('click', () => {
    ctx.onUndoLocal();
    ctx.send({ t: 'undo_stroke' });
  });
  root.querySelector('[data-action="canvas-redo"]')?.addEventListener('click', () => {
    ctx.onRedoLocal();
  });
  root.querySelector('[data-action="canvas-clear"]')?.addEventListener('click', () => {
    ctx.onClearLocal();
    ctx.send({ t: 'clear_canvas' });
  });

  return () => {
    canvasHandle?.destroy();
  };
}
