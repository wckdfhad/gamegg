import type { PlayerView } from './protocol';

export function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

export function fmtTime(ms: number): string {
  const secs = Math.max(0, Math.ceil(ms / 1000));
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export function playerOf(players: PlayerView[], id: number | null | undefined): PlayerView | undefined {
  if (id == null) return undefined;
  return players.find((p) => p.id === id);
}

export function playerName(players: PlayerView[], id: number | null | undefined): string {
  if (id == null) return 'Skip';
  return playerOf(players, id)?.name ?? `Player ${id}`;
}

export function modeTitle(mode: string): string {
  switch (mode) {
    case 'mafia':
      return 'Mafia';
    case 'draw':
      return 'Draw & Guess';
    case 'phone':
      return 'Telephone';
    default:
      return mode;
  }
}

export function formatPaused(p: string): string {
  return /^paused\b/i.test(p.trim()) ? p : `Paused: ${p}`;
}

export async function shareOrCopyInvite(
  url: string,
  code: string,
  onToast: (msg: string, tone?: 'good' | 'warn' | 'bad') => void
): Promise<void> {
  if (typeof navigator.share === 'function') {
    try {
      await navigator.share({
        title: `Join my GameGG room (${code})`,
        text: `Hop into GameGG room ${code}!`,
        url,
      });
      onToast('Invite shared!', 'good');
      return;
    } catch (err) {
      if (err instanceof Error && err.name === 'AbortError') {
        return;
      }
      // Fall through to clipboard
    }
  }
  try {
    await navigator.clipboard.writeText(url);
    onToast(`Copied invite link for ${code}`, 'good');
  } catch {
    onToast(`Invite link: ${url}`, 'warn');
  }
}
