import { RoomDO } from "./room";

export { RoomDO };

export interface Env {
  ROOMS: DurableObjectNamespace<RoomDO>;
}

const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

function generateRoomCode(): string {
  const bytes = new Uint8Array(4);
  crypto.getRandomValues(bytes);
  let code = "";
  for (let i = 0; i < 4; i++) {
    code += CODE_ALPHABET[bytes[i] % CODE_ALPHABET.length];
  }
  return code;
}

function corsHeaders(): HeadersInit {
  return {
    "Access-Control-Allow-Origin": "*",
    "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
    "Access-Control-Allow-Headers": "Content-Type, Upgrade, Connection",
  };
}

function jsonResponse(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "Content-Type": "application/json",
      ...corsHeaders(),
    },
  });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: corsHeaders() });
    }

    const url = new URL(request.url);

    if (request.method === "GET" && url.pathname === "/api/health") {
      return jsonResponse({ ok: true });
    }

    if (request.method === "GET" && url.pathname === "/ws") {
      const upgradeHeader = request.headers.get("Upgrade");
      if (!upgradeHeader || upgradeHeader.toLowerCase() !== "websocket") {
        return new Response("Expected Upgrade: websocket", {
          status: 426,
          headers: corsHeaders(),
        });
      }

      const rawCode = url.searchParams.get("code")?.trim().toUpperCase();
      let code: string;
      if (rawCode && rawCode.length > 0) {
        if (!/^[A-Z0-9]{4}$/.test(rawCode)) {
          return jsonResponse({ error: "Invalid room code; expected 4 alphanumeric characters." }, 400);
        }
        code = rawCode;
      } else {
        code = generateRoomCode();
      }

      const id = env.ROOMS.idFromName(code);
      const stub = env.ROOMS.get(id);

      const forwardUrl = new URL(request.url);
      forwardUrl.searchParams.set("code", code);
      const forwardReq = new Request(forwardUrl.toString(), request);
      return stub.fetch(forwardReq);
    }

    return jsonResponse({ error: "Not found" }, 404);
  },
};
