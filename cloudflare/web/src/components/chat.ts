import type { ChatMsg } from '../protocol';
import { escapeHtml } from '../utils';

export function renderChatMessagesHtml(msgs: ChatMsg[], youId: number): string {
  if (msgs.length === 0) {
    return `<div class="chat-empty">No messages yet.</div>`;
  }
  return msgs
    .map((m) => {
      const isMe = m.from === youId;
      if (m.kind === 'system' || m.from === null) {
        return `<div class="chat-msg is-system">${escapeHtml(m.text)}</div>`;
      }
      const kindCls =
        m.kind === 'correct'
          ? 'is-correct'
          : m.kind === 'close'
          ? 'is-close'
          : m.kind === 'guessed_chat'
          ? 'is-guessed'
          : '';
      return `<div class="chat-msg ${kindCls} ${isMe ? 'is-me' : ''}">
        <span class="chat-author">${escapeHtml(m.name)}:</span>
        <span class="chat-text">${escapeHtml(m.text)}</span>
      </div>`;
    })
    .join('');
}

export function renderChatBoxHtml(opts: {
  idPrefix: string;
  msgs: ChatMsg[];
  youId: number;
  canSend: boolean;
  placeholder: string;
  sendLabel?: string;
  maxLen?: number;
}): string {
  return `
    <div class="chat-box" data-chat-root="${opts.idPrefix}">
      <div class="chat-list" id="${opts.idPrefix}-list">
        ${renderChatMessagesHtml(opts.msgs, opts.youId)}
      </div>
      <form class="chat-form" data-chat-form="${opts.idPrefix}">
        <input
          type="text"
          class="input chat-input"
          id="${opts.idPrefix}-input"
          placeholder="${escapeHtml(opts.placeholder)}"
          maxlength="${opts.maxLen ?? 240}"
          autocomplete="off"
          ${opts.canSend ? '' : 'disabled'}
        />
        <button type="submit" class="btn btn-primary chat-send" ${opts.canSend ? '' : 'disabled'}>
          ${escapeHtml(opts.sendLabel ?? 'Send')}
        </button>
      </form>
    </div>
  `;
}

export function scrollChatToBottom(listEl: HTMLElement | null): void {
  if (!listEl) return;
  const nearBottom = listEl.scrollHeight - listEl.scrollTop - listEl.clientHeight < 90;
  if (nearBottom || listEl.dataset.initialized !== '1') {
    listEl.scrollTop = listEl.scrollHeight;
    listEl.dataset.initialized = '1';
  }
}
