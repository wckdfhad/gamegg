import type { DrawShape, DrawToolState } from '../canvas';
import { DRAW_PALETTE } from '../protocol';

const SHAPES: { id: DrawShape; label: string; title: string }[] = [
  { id: 'pen', label: 'Pen', title: 'pen' },
  { id: 'line', label: '╱', title: 'line' },
  { id: 'rect', label: '▭', title: 'rect' },
  { id: 'circle', label: '◯', title: 'circle' },
  { id: 'triangle', label: '△', title: 'triangle' },
];

export function renderDrawToolbarHtml(tool: DrawToolState, enabled: boolean): string {
  const shapes = SHAPES.map((s) => {
    const active = !tool.eraser && tool.shape === s.id;
    return `<button
      type="button"
      class="btn btn-tool ${active ? 'is-active' : ''}"
      data-action="tool-shape"
      data-shape="${s.id}"
      aria-label="${s.title}"
      title="${s.title}"
      ${enabled ? '' : 'disabled'}
    >${s.label}</button>`;
  }).join('');

  const swatches = DRAW_PALETTE.map((hex, idx) => {
    const active = !tool.eraser && tool.color === idx;
    return `<button
      type="button"
      class="swatch-btn ${active ? 'is-active' : ''}"
      style="--swatch:${hex}"
      data-action="tool-color"
      data-color="${idx}"
      aria-label="Color ${idx + 1}"
      ${enabled ? '' : 'disabled'}
    ></button>`;
  }).join('');

  return `
    <div class="draw-toolbar ${enabled ? '' : 'is-disabled'}">
      <div class="toolbar-group shapes">${shapes}</div>
      <div class="toolbar-group">${swatches}</div>
      <div class="toolbar-group">
        <button type="button" class="btn btn-tool ${!tool.eraser && tool.size === 1 ? 'is-active' : ''}" data-action="tool-size" data-size="1" ${enabled ? '' : 'disabled'}>Thin</button>
        <button type="button" class="btn btn-tool ${!tool.eraser && tool.size >= 2 ? 'is-active' : ''}" data-action="tool-size" data-size="2" ${enabled ? '' : 'disabled'}>Thick</button>
        <button type="button" class="btn btn-tool ${tool.eraser ? 'is-active' : ''}" data-action="tool-eraser" ${enabled ? '' : 'disabled'}>Eraser</button>
      </div>
      <div class="toolbar-group">
        <button type="button" class="btn btn-tool" data-action="canvas-undo" title="Undo (Ctrl+Z)" ${enabled ? '' : 'disabled'}>Undo</button>
        <button type="button" class="btn btn-tool" data-action="canvas-redo" title="Redo (Ctrl+Y)" ${enabled ? '' : 'disabled'}>Redo</button>
        <button type="button" class="btn btn-tool btn-tool-danger" data-action="canvas-clear" ${enabled ? '' : 'disabled'}>Clear</button>
      </div>
    </div>
  `;
}
