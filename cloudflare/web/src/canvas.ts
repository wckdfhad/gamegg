import { DRAW_PALETTE, type Stroke } from './protocol';

export interface DrawToolState {
  color: number;
  size: number; // 1 = thin, 2 = thick
  eraser: boolean;
  bucket: boolean;
  customHex: string | null;
}

export const CANVAS_BG = '#F6F6FB';

function parseHexRgb(hex: string): [number, number, number] {
  const clean = hex.replace('#', '');
  if (clean.length === 3) {
    return [
      parseInt(clean[0] + clean[0], 16) || 0,
      parseInt(clean[1] + clean[1], 16) || 0,
      parseInt(clean[2] + clean[2], 16) || 0,
    ];
  }
  const n = parseInt(clean.slice(0, 6), 16);
  if (Number.isNaN(n)) return [27, 29, 42];
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function floodFill(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  sx: number,
  sy: number,
  fillHex: string,
  tolerance = 28
): void {
  if (sx < 0 || sy < 0 || sx >= w || sy >= h) return;
  const img = ctx.getImageData(0, 0, w, h);
  const data = img.data;
  const [fr, fg, fb] = parseHexRgb(fillHex);

  const startIdx = (sy * w + sx) * 4;
  const sr = data[startIdx];
  const sg = data[startIdx + 1];
  const sb = data[startIdx + 2];

  if (Math.abs(sr - fr) <= 2 && Math.abs(sg - fg) <= 2 && Math.abs(sb - fb) <= 2) {
    return;
  }

  const visited = new Uint8Array(w * h);
  const matches = (p: number): boolean => {
    const i = p * 4;
    return (
      Math.abs(data[i] - sr) <= tolerance &&
      Math.abs(data[i + 1] - sg) <= tolerance &&
      Math.abs(data[i + 2] - sb) <= tolerance
    );
  };
  const paint = (p: number) => {
    const i = p * 4;
    data[i] = fr;
    data[i + 1] = fg;
    data[i + 2] = fb;
    data[i + 3] = 255;
    visited[p] = 1;
  };

  const stack: number[] = [sx, sy];
  while (stack.length > 0) {
    const y = stack.pop()!;
    const x = stack.pop()!;
    let lx = x;
    while (lx >= 0 && !visited[y * w + lx] && matches(y * w + lx)) {
      lx--;
    }
    lx++;
    let rx = x;
    while (rx < w && !visited[y * w + rx] && matches(y * w + rx)) {
      rx++;
    }
    rx--;

    let spanAbove = false;
    let spanBelow = false;
    for (let cx = lx; cx <= rx; cx++) {
      paint(y * w + cx);
      if (y > 0) {
        const up = (y - 1) * w + cx;
        const ok = !visited[up] && matches(up);
        if (!spanAbove && ok) {
          stack.push(cx, y - 1);
          spanAbove = true;
        } else if (spanAbove && !ok) {
          spanAbove = false;
        }
      }
      if (y + 1 < h) {
        const dn = (y + 1) * w + cx;
        const ok = !visited[dn] && matches(dn);
        if (!spanBelow && ok) {
          stack.push(cx, y + 1);
          spanBelow = true;
        } else if (spanBelow && !ok) {
          spanBelow = false;
        }
      }
    }
  }
  ctx.putImageData(img, 0, 0);
}

export function renderStrokesToCanvas(
  canvas: HTMLCanvasElement,
  strokes: Stroke[],
  liveStroke?: Stroke | null
): void {
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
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
    const color = s.erase ? CANVAS_BG : (s.hex || DRAW_PALETTE[s.c % DRAW_PALETTE.length] || DRAW_PALETTE[0]);

    if (s.fill) {
      const sx = Math.round(s.pts[0][0] * targetW);
      const sy = Math.round(s.pts[0][1] * targetH);
      floodFill(ctx, targetW, targetH, sx, sy, color, 28);
      return;
    }

    const thick = (s.sz >= 2 ? 9.0 : 4.0) * scale;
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
    const tool = getTool();
    const pt = toNorm(ev);

    if (tool.bucket && !tool.eraser) {
      onCommitStroke({
        c: tool.color,
        sz: tool.size,
        erase: false,
        hex: tool.customHex ?? undefined,
        fill: true,
        pts: [pt],
      });
      return;
    }

    activePointerId = ev.pointerId;
    try {
      canvas.setPointerCapture(ev.pointerId);
    } catch {
      // ignore
    }
    liveStroke = {
      c: tool.color,
      sz: tool.size,
      erase: tool.eraser,
      hex: tool.customHex ?? undefined,
      pts: [pt],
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
