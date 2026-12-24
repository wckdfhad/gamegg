import { DurableObject } from "cloudflare:workers";
import { initSync, RoomEngine } from "../../core/pkg/gamegg_core.js";
import wasmModule from "../../core/pkg/gamegg_core_bg.wasm";
import type { Env } from "./index";

let wasmInitialized = false;
function ensureWasm(): void {
  if (!wasmInitialized) {
    initSync({ module: wasmModule });
    wasmInitialized = true;
  }
}

interface WsAttachment {
  connId: number;
}

interface OutboundMsg {
  conn_id: number;
  json: string;
}

interface EngineStepResult {
  messages: OutboundMsg[];
  next_alarm_ms: number | null;
  should_delete: boolean;
  persist?: boolean;
}

const STORAGE_CODE_KEY = "room_code";
const STORAGE_STATE_KEY = "engine_state";
const STORAGE_NEXT_CONN_KEY = "next_conn_id";

export class RoomDO extends DurableObject<Env> {
  private engine: RoomEngine | null = null;
  private roomCode: string | null = null;

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const code = url.searchParams.get("code")?.trim().toUpperCase();
    const upgradeHeader = request.headers.get("Upgrade");
    if (!upgradeHeader || upgradeHeader.toLowerCase() !== "websocket") {
      return new Response("Expected WebSocket upgrade", { status: 426 });
    }

    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);

    const nextConnId = ((await this.ctx.storage.get<number>(STORAGE_NEXT_CONN_KEY)) ?? 0) + 1;
    const batch: Record<string, unknown> = { [STORAGE_NEXT_CONN_KEY]: nextConnId };
    if (code && !this.roomCode) {
      this.roomCode = code;
      batch[STORAGE_CODE_KEY] = code;
    }
    await this.ctx.storage.put(batch);

    const attachment: WsAttachment = { connId: nextConnId };
    server.serializeAttachment(attachment);
    this.ctx.acceptWebSocket(server);

    return new Response(null, {
      status: 101,
      webSocket: client,
    });
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    const attachment = ws.deserializeAttachment() as WsAttachment | null;
    if (!attachment) return;

    const text =
      typeof message === "string" ? message : new TextDecoder().decode(message);

    try {
      const nowMs = Date.now();
      const engine = await this.ensureEngine(nowMs);
      const resultJson = engine.handle_c2s(attachment.connId, text, nowMs);
      await this.applyResult(engine, resultJson);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Server error";
      try {
        ws.send(JSON.stringify({ t: "error", msg }));
      } catch {
        // ignore send failure
      }
    }
  }

  async webSocketClose(
    ws: WebSocket,
    _code: number,
    _reason: string,
    _wasClean: boolean
  ): Promise<void> {
    await this.handleDisconnect(ws);
  }

  async webSocketError(ws: WebSocket, _error: unknown): Promise<void> {
    await this.handleDisconnect(ws);
  }

  async alarm(): Promise<void> {
    const nowMs = Date.now();
    const engine = await this.ensureEngine(nowMs);
    const resultJson = engine.tick(nowMs);
    await this.applyResult(engine, resultJson);
  }

  private async handleDisconnect(ws: WebSocket): Promise<void> {
    const attachment = ws.deserializeAttachment() as WsAttachment | null;
    if (!attachment) return;

    const nowMs = Date.now();
    const engine = await this.ensureEngine(nowMs);
    const resultJson = engine.on_disconnect(attachment.connId, nowMs);
    await this.applyResult(engine, resultJson);

    try {
      ws.close(1000, "closed");
    } catch {
      // Ignore if already closed
    }
  }

  private async ensureEngine(nowMs: number): Promise<RoomEngine> {
    ensureWasm();
    if (this.engine) return this.engine;

    if (!this.roomCode) {
      this.roomCode = (await this.ctx.storage.get<string>(STORAGE_CODE_KEY)) ?? "ROOM";
    }

    const savedState = await this.ctx.storage.get<string>(STORAGE_STATE_KEY);
    if (savedState) {
      this.engine = RoomEngine.import_state(savedState);
    } else {
      this.engine = new RoomEngine(this.roomCode, nowMs);
    }
    return this.engine;
  }

  private async applyResult(engine: RoomEngine, resultJson: string): Promise<void> {
    const parsed = JSON.parse(resultJson) as EngineStepResult;

    if (parsed.messages && parsed.messages.length > 0) {
      const socketsByConn = new Map<number, WebSocket>();
      for (const ws of this.ctx.getWebSockets()) {
        const att = ws.deserializeAttachment() as WsAttachment | null;
        if (att) {
          socketsByConn.set(att.connId, ws);
        }
      }

      for (const msg of parsed.messages) {
        const target = socketsByConn.get(msg.conn_id);
        if (target) {
          try {
            target.send(msg.json);
          } catch {
            // Socket may have closed; ignore send failure
          }
        }
      }
    }

    if (parsed.should_delete) {
      this.engine = null;
      await this.ctx.storage.delete([STORAGE_STATE_KEY, STORAGE_CODE_KEY, STORAGE_NEXT_CONN_KEY]);
      await this.ctx.storage.deleteAlarm();
      return;
    }

    if (parsed.persist !== false) {
      await this.ctx.storage.put(STORAGE_STATE_KEY, engine.export_state());
    }

    if (parsed.next_alarm_ms !== null && parsed.next_alarm_ms !== undefined) {
      const alarmTime = Math.max(Date.now(), Math.floor(parsed.next_alarm_ms));
      await this.ctx.storage.setAlarm(alarmTime);
    } else {
      await this.ctx.storage.deleteAlarm();
    }
  }
}
