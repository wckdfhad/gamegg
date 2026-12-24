import type { Avatar, C2S, S2C } from './protocol';

export interface SavedSession {
  code: string;
  token: string;
  name: string;
  avatar: Avatar;
}

const SESSION_KEY = 'gamegg_session_v1';
const PROFILE_KEY = 'gamegg_profile_v1';

export function loadSavedSession(): SavedSession | null {
  try {
    const raw = sessionStorage.getItem(SESSION_KEY) ?? localStorage.getItem(SESSION_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<SavedSession>;
    if (parsed.code && parsed.token) {
      return {
        code: String(parsed.code).toUpperCase(),
        token: String(parsed.token),
        name: String(parsed.name ?? 'Player'),
        avatar: parsed.avatar ?? { color: 0, body: 0, hat: 0 },
      };
    }
  } catch {
    // ignore
  }
  return null;
}

export function saveSession(s: SavedSession): void {
  const json = JSON.stringify(s);
  try {
    sessionStorage.setItem(SESSION_KEY, json);
    localStorage.setItem(SESSION_KEY, json);
  } catch {
    // ignore
  }
}

export function clearSession(): void {
  try {
    sessionStorage.removeItem(SESSION_KEY);
    localStorage.removeItem(SESSION_KEY);
  } catch {
    // ignore
  }
}

export function loadSavedProfile(): { name: string; avatar: Avatar } {
  try {
    const raw = localStorage.getItem(PROFILE_KEY);
    if (raw) {
      const p = JSON.parse(raw) as { name?: string; avatar?: Avatar };
      return {
        name: typeof p.name === 'string' ? p.name : '',
        avatar: p.avatar ?? { color: 0, body: 0, hat: 0 },
      };
    }
  } catch {
    // ignore
  }
  return { name: '', avatar: { color: Math.floor(Math.random() * 8), body: 0, hat: 0 } };
}

export function saveProfile(name: string, avatar: Avatar): void {
  try {
    localStorage.setItem(PROFILE_KEY, JSON.stringify({ name, avatar }));
  } catch {
    // ignore
  }
}

export function parseJoinCodeFromUrl(): string | null {
  try {
    const url = new URL(window.location.href);
    const q = url.searchParams.get('join') ?? url.searchParams.get('code');
    if (q) {
      const cleaned = q.trim().toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 6);
      if (cleaned) return cleaned;
    }
    const m = url.pathname.match(/\/join\/([A-Za-z0-9]+)/i);
    if (m && m[1]) {
      return m[1].toUpperCase().slice(0, 6);
    }
  } catch {
    // ignore
  }
  return null;
}

export function buildInviteUrl(code: string): string {
  const origin = window.location.origin;
  return `${origin}/join/${encodeURIComponent(code)}`;
}

export function resolveWsUrl(code?: string | null): string {
  const envUrl = (import.meta.env.VITE_WS_URL as string | undefined)?.trim();
  let base: string;
  if (envUrl) {
    base = envUrl.replace(/^https:\/\//i, 'wss://').replace(/^http:\/\//i, 'ws://');
  } else if (window.location.hostname.endsWith('.pages.dev')) {
    base = 'wss://gamegg-worker.mailio-support.workers.dev/ws';
  } else {
    const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    base = `${proto}//${window.location.host}/ws`;
  }
  const u = new URL(base, window.location.href);
  if (code) {
    u.searchParams.set('code', code);
  }
  return u.toString();
}

export type NetStatus = 'disconnected' | 'connecting' | 'connected';

export interface NetCallbacks {
  onStatus: (status: NetStatus, label?: string) => void;
  onMessage: (msg: S2C) => void;
  onClose: (reason: string) => void;
}

export class GameNet {
  private ws: WebSocket | null = null;
  private pingTimer: number | null = null;
  private connectTimer: number | null = null;
  private callbacks: NetCallbacks;

  constructor(callbacks: NetCallbacks) {
    this.callbacks = callbacks;
  }

  connect(code: string | null, hello: Extract<C2S, { t: 'hello' }>): void {
    this.disconnect(false);
    let url: string;
    try {
      url = resolveWsUrl(code);
    } catch {
      this.callbacks.onStatus('disconnected');
      this.callbacks.onClose('Invalid WebSocket URL.');
      return;
    }
    this.callbacks.onStatus('connecting', code ? `Joining room ${code}…` : 'Creating room…');

    let ws: WebSocket;
    try {
      ws = new WebSocket(url);
    } catch (err) {
      this.callbacks.onStatus('disconnected');
      this.callbacks.onClose(err instanceof Error ? err.message : 'Failed to open WebSocket.');
      return;
    }
    this.ws = ws;

    this.connectTimer = window.setTimeout(() => {
      if (this.ws !== ws || ws.readyState === WebSocket.OPEN) return;
      this.disconnect(false);
      this.callbacks.onStatus('disconnected');
      this.callbacks.onClose('Connection timed out.');
    }, 10000);

    ws.onopen = () => {
      if (this.ws !== ws) return;
      this.stopConnectTimer();
      this.callbacks.onStatus('connected');
      this.send(hello);
      this.startPing();
    };

    ws.onmessage = (ev) => {
      if (this.ws !== ws) return;
      try {
        const msg = JSON.parse(String(ev.data)) as S2C;
        this.callbacks.onMessage(msg);
      } catch {
        // ignore malformed
      }
    };

    ws.onerror = () => {
      if (this.ws !== ws) return;
      // onclose will fire next
    };

    ws.onclose = (ev) => {
      if (this.ws !== ws) return;
      this.stopConnectTimer();
      this.stopPing();
      this.ws = null;
      this.callbacks.onStatus('disconnected');
      this.callbacks.onClose(ev.reason || 'Connection closed.');
    };
  }

  send(msg: C2S): void {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(msg));
    }
  }

  isConnected(): boolean {
    return this.ws !== null && (this.ws.readyState === WebSocket.OPEN || this.ws.readyState === WebSocket.CONNECTING);
  }

  disconnect(notify = true): void {
    this.stopConnectTimer();
    this.stopPing();
    if (this.ws) {
      const ws = this.ws;
      this.ws = null;
      ws.onopen = null;
      ws.onmessage = null;
      ws.onerror = null;
      ws.onclose = null;
      try {
        ws.close();
      } catch {
        // ignore
      }
    }
    if (notify) {
      this.callbacks.onStatus('disconnected');
    }
  }

  private startPing(): void {
    this.stopPing();
    this.pingTimer = window.setInterval(() => {
      this.send({ t: 'ping' });
    }, 20000);
  }

  private stopPing(): void {
    if (this.pingTimer !== null) {
      clearInterval(this.pingTimer);
      this.pingTimer = null;
    }
  }

  private stopConnectTimer(): void {
    if (this.connectTimer !== null) {
      clearTimeout(this.connectTimer);
      this.connectTimer = null;
    }
  }
}
