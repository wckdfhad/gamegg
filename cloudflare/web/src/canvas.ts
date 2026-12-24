import { DRAW_PALETTE, type Stroke } from './protocol';

export interface DrawToolState {
  color: number;
  size: number; // 1 = thin, 2 = thick
  eraser: boolean;
}

export const CANVAS_BG = '#F6F6FB';

export function renderStrokesToCanvas(
  canvas: HTMLCanvasElement,
  strokes: Stroke[],
  liveStroke?: Stroke | null
): void {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  const dpr = window.devicePixelRatio || 1;
  const cssW = canvas.clientWidth || canvas.width / dpr;
  const cssH = canvas.clientHeight || canvas.height / dpr;
  if (cssW <= 0 || cssH <= 0) return;

  const targetW = Math.round(cssW * dpr);
  const targetH = Math.round(cssH * dpr);
  if (canvas.width !== targetW || canvas.height !== targetH) {
    canvas.width = targetW;
    canvas.height = targetH;
  }

  ctx.save();
  ctx.scale(dpr, dpr);
  ctx.fillStyle = CANVAS_BG;
  ctx.fillRect(0, 0, cssW, cssH);

  const scale = Math.max(0.5, Math.max(cssW, cssH) / 640);

  const drawOne = (s: Stroke) => {
    if (!s.pts || s.pts.length === 0) return;
    const thick = (s.sz >= 2 ? 9.0 : 4.0) * scale;
    const color = s.erase ? CANVAS_BG : (DRAW_PALETTE[s.c % DRAW_PALETTE.length] ?? DRAW_PALETTE[0]);
    ctx.strokeStyle = color;
    ctx.fillStyle = color;
    ctx.lineWidth = thick;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    if (s.pts.length === 1) {
      const [nx, ny] = s.pts[0];
      ctx.beginPath();
      ctx.arc(nx * cssW, ny * cssH, thick * 0.5, 0, Math.PI * 2);
      ctx.fill();
      return;
    }

    ctx.beginPath();
    ctx.moveTo(s.pts[0][0] * cssW, s.pts[0][1] * cssH);
    for (let i = 1; i < s.pts.length; i++) {
      ctx.lineTo(s.pts[i][0] * cssW, s.pts[i][1] * cssH);
    }
    ctx.stroke();
  };

  for (const s of strokes) {
    drawOne(s);
  }
  if (liveStroke) {
    drawOne(liveStroke);
  }
  ctx.restore();
}

export interface InteractiveCanvasHandle {
  update: (strokes: Stroke[], interactive: boolean) => void;
  destroy: () => void;
}

export function attachInteractiveCanvas(
  canvas: HTMLCanvasElement,
  getTool: () => DrawToolState,
  onCommitStroke: (stroke: Stroke) => void
): InteractiveCanvasHandle {
  let currentStrokes: Stroke[] = [];
  let isInteractive = false;
  let activePointerId: number | null = null;
  let liveStroke: Stroke | null = null;

  const toNorm = (ev: PointerEvent): [number, number] => {
    const rect = canvas.getBoundingClientRect();
    const x = rect.width > 0 ? (ev.clientX - rect.left) / rect.width : 0;
    const y = rect.height > 0 ? (ev.clientY - rect.top) / rect.height : 0;
    return [
      Math.max(0, Math.min(1, Number(x.toFixed(4)))),
      Math.max(0, Math.min(1, Number(y.toFixed(4)))),
    ];
  };

  const redraw = () => {
    renderStrokesToCanvas(canvas, currentStrokes, liveStroke);
  };

  const onPointerDown = (ev: PointerEvent) => {
    if (!isInteractive || activePointerId !== null) return;
    if (ev.button !== 0 && ev.pointerType === 'mouse') return;
    ev.preventDefault();
    activePointerId = ev.pointerId;
    try {
      canvas.setPointerCapture(ev.pointerId);
    } catch {
      // ignore
    }
    const tool = getTool();
    liveStroke = {
      c: tool.color,
      sz: tool.size,
      erase: tool.eraser,
      pts: [toNorm(ev)],
    };
    redraw();
  };

  const onPointerMove = (ev: PointerEvent) => {
    if (!isInteractive || ev.pointerId !== activePointerId || !liveStroke) return;
    ev.preventDefault();
    const pt = toNorm(ev);
    const last = liveStroke.pts[liveStroke.pts.length - 1];
    const dx = pt[0] - last[0];
    const dy = pt[1] - last[1];
    if (dx * dx + dy * dy >= 0.000015) {
      liveStroke.pts.push(pt);
      redraw();
    }
  };

  const finishStroke = (ev: PointerEvent) => {
    if (ev.pointerId !== activePointerId) return;
    activePointerId = null;
    try {
      if (canvas.hasPointerCapture(ev.pointerId)) {
        canvas.releasePointerCapture(ev.pointerId);
      }
    } catch {
      // ignore
    }
    if (liveStroke && liveStroke.pts.length > 0) {
      const committed = liveStroke;
      liveStroke = null;
      if (committed.pts.length === 1) {
        committed.pts.push([committed.pts[0][0], committed.pts[0][1]]);
      }
      onCommitStroke(committed);
    } else {
      liveStroke = null;
    }
    redraw();
  };

  canvas.addEventListener('pointerdown', onPointerDown);
  canvas.addEventListener('pointermove', onPointerMove);
  canvas.addEventListener('pointerup', finishStroke);
  canvas.addEventListener('pointercancel', finishStroke);

  const ro = new ResizeObserver(() => redraw());
  ro.observe(canvas);

  return {
    update(strokes: Stroke[], interactive: boolean) {
      currentStrokes = strokes;
      isInteractive = interactive;
      canvas.style.cursor = interactive ? 'crosshair' : 'default';
      if (!interactive && activePointerId !== null) {
        activePointerId = null;
        liveStroke = null;
      }
      redraw();
    },
    destroy() {
      ro.disconnect();
      canvas.removeEventListener('pointerdown', onPointerDown);
      canvas.removeEventListener('pointermove', onPointerMove);
      canvas.removeEventListener('pointerup', finishStroke);
      canvas.removeEventListener('pointercancel', finishStroke);
    },
  };
}
