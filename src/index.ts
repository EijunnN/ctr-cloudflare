import { z } from "zod";

export { GameRoom } from "./game-room";

const NicknameSchema = z.object({
  nickname: z.string().trim().min(2).max(16).regex(/^[\p{L}\p{N}_-]+$/u),
});

const RoomCodeSchema = z.string().regex(/^[A-HJ-NP-Z2-9]{8}$/);
const ROOM_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

function randomRoomCode(): string {
  const random = new Uint8Array(8);
  crypto.getRandomValues(random);
  return Array.from(random, (byte) => ROOM_ALPHABET[byte % ROOM_ALPHABET.length]).join("");
}

function jsonError(error: string, status: number): Response {
  return Response.json({ error }, { status });
}

async function parseNickname(request: Request): Promise<string | null> {
  const result = NicknameSchema.safeParse(await request.json().catch(() => null));
  return result.success ? result.data.nickname : null;
}

async function createRoom(request: Request, env: Env): Promise<Response> {
  const nickname = await parseNickname(request);
  if (!nickname) return jsonError("invalid_nickname", 400);

  for (let attempt = 0; attempt < 5; attempt += 1) {
    const roomCode = randomRoomCode();
    const stub = env.GAME_ROOMS.getByName(roomCode, { locationHint: "sam" });
    const result = await stub.create(roomCode, nickname);
    if (result.created) return Response.json(result.session, { status: 201 });
  }
  return jsonError("room_code_exhausted", 503);
}

async function joinRoom(request: Request, env: Env, roomCode: string): Promise<Response> {
  const nickname = await parseNickname(request);
  if (!nickname) return jsonError("invalid_nickname", 400);
  const stub = env.GAME_ROOMS.getByName(roomCode);
  const result = await stub.join(roomCode, nickname);
  if (!result.joined) {
    const status = result.reason === "room_not_found" ? 404 : result.reason === "room_full" ? 409 : 422;
    return jsonError(result.reason, status);
  }
  return Response.json(result.session, { status: 201 });
}

async function route(request: Request, env: Env): Promise<Response> {
  const url = new URL(request.url);
  if (request.method === "GET" && url.pathname === "/health") {
    return Response.json({ ok: true, protocol: 1 });
  }
  if (request.method === "POST" && url.pathname === "/v1/rooms") {
    return createRoom(request, env);
  }

  const match = url.pathname.match(/^\/v1\/rooms\/([^/]+)\/(join|connect)$/);
  if (!match) return jsonError("not_found", 404);
  const codeResult = RoomCodeSchema.safeParse(match[1]?.toUpperCase());
  if (!codeResult.success) return jsonError("invalid_room_code", 400);

  if (match[2] === "join" && request.method === "POST") {
    return joinRoom(request, env, codeResult.data);
  }
  if (match[2] === "connect" && request.headers.get("Upgrade")?.toLowerCase() === "websocket") {
    return env.GAME_ROOMS.getByName(codeResult.data).fetch(request);
  }
  return jsonError("method_not_allowed", 405);
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    try {
      return await route(request, env);
    } catch (error) {
      console.error(JSON.stringify({
        message: "request_failed",
        error: error instanceof Error ? error.message : String(error),
        path: new URL(request.url).pathname,
      }));
      return jsonError("internal_error", 500);
    }
  },
} satisfies ExportedHandler<Env>;
