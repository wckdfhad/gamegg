import type { DrawToolState } from '../canvas';
import { DRAW_PALETTE } from '../protocol';

export function renderDrawToolbarHtml(tool: DrawToolState, enabled: boolean, canUndo = true): string {
  const swatches = DRAW_PALETTE.map((hex, idx) => {
    const active = !tool.eraser && !tool.customHex && tool.color === idx;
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

  const wheelValue = tool.customHex || DRAW_PALETTE[tool.color % DRAW_PALETTE.length] || '#1B1D2A';

  return `
    <div class="draw-toolbar ${enabled ? '' : 'is-disabled'}">
      <div class="toolbar-group">
        <button type="button" class="btn btn-tool ${!tool.eraser && !tool.bucket ? 'is-active' : ''}" data-action="tool-pen" ${enabled ? '' : 'disabled'}>Pen</button>
        <button type="button" class="btn btn-tool ${!tool.eraser && tool.bucket ? 'is-active' : ''}" data-action="tool-bucket" ${enabled ? '' : 'disabled'}>Bucket</button>
        <button type="button" class="btn btn-tool ${tool.eraser ? 'is-active' : ''}" data-action="tool-eraser" ${enabled ? '' : 'disabled'}>Eraser</button>
      </div>
      <div class="toolbar-group">
        ${swatches}
        <label class="color-wheel-wrap ${!tool.eraser && tool.customHex ? 'is-active' : ''}" title="Custom color">
          <input
            type="color"
            class="color-wheel-input"
            data-action="tool-custom-color"
            value="${wheelValue}"
            aria-label="Custom color picker"
            ${enabled ? '' : 'disabled'}
          />
        </label>
      </div>
      <div class="toolbar-group">
        <button type="button" class="btn btn-tool ${!tool.eraser && tool.size === 1 ? 'is-active' : ''}" data-action="tool-size" data-size="1" ${enabled ? '' : 'disabled'}>Thin</button>
        <button type="button" class="btn btn-tool ${!tool.eraser && tool.size >= 2 ? 'is-active' : ''}" data-action="tool-size" data-size="2" ${enabled ? '' : 'disabled'}>Thick</button>
      </div>
      <div class="toolbar-group">
        <button type="button" class="btn btn-tool" data-action="canvas-undo" title="Undo (Ctrl+Z)" ${enabled && canUndo ? '' : 'disabled'}>Undo</button>
        <button type="button" class="btn btn-tool" data-action="canvas-redo" title="Redo (Ctrl+Y)" ${enabled ? '' : 'disabled'}>Redo</button>
        <button type="button" class="btn btn-tool btn-tool-danger" data-action="canvas-clear" ${enabled ? '' : 'disabled'}>Clear</button>
      </div>
    </div>
  `;
}
