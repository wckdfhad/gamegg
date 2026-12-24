import { DRAW_PALETTE, type Stroke } from './protocol';

export type DrawShape = 'pen' | 'line' | 'rect' | 'circle' | 'triangle';

export interface DrawToolState {
  color: number;
  size: number; // 1 = thin, 2 = thick
  eraser: boolean;
  shape: DrawShape;
}

export const CANVAS_BG = '#F6F6FB';

function buildShapePts(
  shape: DrawShape,
  p0: [number, number],
  p1: [number, number]
): [number, number][] {
  const [x0, y0] = p0;
  const [x1, y1] = p1;
  const r4 = (n: number) => Number(Math.max(0, Math.min(1, n)).toFixed(4));

  if (shape === 'line') {
    return [p0, p1];
  }
  if (shape === 'rect') {
    return [p0, [x1, y0], p1, [x0, y1], p0];
  }
  if (shape === 'triangle') {
    const mx = r4((x0 + x1) / 2);
    return [[mx, y0], p1, [x0, y1], [mx, y0]];
  }
  if (shape === 'circle') {
    const cx = (x0 + x1) / 2;
    const cy = (y0 + y1) / 2;
    const rx = Math.abs(x1 - x0) / 2;
    const ry = Math.abs(y1 - y0) / 2;
    const steps = 36;
    const pts: [number, number][] = [];
    for (let i = 0; i <= steps; i++) {
      const a = (i / steps) * Math.PI * 2;
      pts.push([r4(cx + rx * Math.cos(a)), r4(cy + ry * Math.sin(a))]);
    }
    return pts;
  }
  return [p0, p1];
}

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
  let startPt: [number, number] | null = null;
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
    const pt = toNorm(ev);
    startPt = pt;
    liveStroke = {
      c: tool.color,
      sz: tool.size,
      erase: tool.eraser,
      pts: [pt],
    };
    redraw();
  };

  const onPointerMove = (ev: PointerEvent) => {
    if (!isInteractive || ev.pointerId !== activePointerId || !liveStroke || !startPt) return;
    ev.preventDefault();
    const tool = getTool();
    const pt = toNorm(ev);
    if (tool.eraser || tool.shape === 'pen') {
      const last = liveStroke.pts[liveStroke.pts.length - 1];
      const dx = pt[0] - last[0];
      const dy = pt[1] - last[1];
      if (dx * dx + dy * dy >= 0.000015) {
        liveStroke.pts.push(pt);
        redraw();
      }
    } else {
      liveStroke.pts = buildShapePts(tool.shape, startPt, pt);
      redraw();
    }
  };

  const finishStroke = (ev: PointerEvent) => {
    if (ev.pointerId !== activePointerId) return;
    activePointerId = null;
    startPt = null;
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
        startPt = null;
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
