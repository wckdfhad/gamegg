declare module "../../core/pkg/gamegg_core_bg.wasm" {
  const mod: WebAssembly.Module;
  export default mod;
}

declare module "../../core/pkg/gamegg_core.js" {
  export function initSync(
    module: { module: WebAssembly.Module } | WebAssembly.Module
  ): unknown;

  export class RoomEngine {
    constructor(code: string, now_ms: number);
    static import_state(json: string): RoomEngine;
    handle_c2s(conn_id: number, json: string, now_ms: number): string;
    on_disconnect(conn_id: number, now_ms: number): string;
    tick(now_ms: number): string;
    next_alarm_ms(): number | undefined;
    snapshot_for(player_id: number, now_ms: number): string;
    export_state(): string;
  }
}
