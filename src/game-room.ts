import { DurableObject } from "cloudflare:workers";
import {
  ClientMessageType,
  MAX_PLAYERS,
  PROTOCOL_VERSION,
  encodePong,
  encodeServerRelay,
  encodeServerInput,
  parseInputPacket,
  parseRelayPacket,
  type InputFrame,
} from "./protocol";

interface ConnectionState {
  playerId: string;
  nickname: string;
  slot: number;
}

interface PlayerRow {
  [key: string]: string | number;
  player_id: string;
  nickname: string;
  slot: number;
  token: string;
  connected: number;
  last_frame: number;
}

export interface Session {
  roomCode: string;
  playerId: string;
  token: string;
  slot: number;
  nickname: string;
}

export type CreateResult =
  | { created: true; session: Session }
  | { created: false };

export type JoinResult =
  | { joined: true; session: Session }
  | { joined: false; reason: "room_not_found" | "room_full" | "nickname_taken" };

export class GameRoom extends DurableObject<Env> {
  private readonly recentInputs = new Map<number, Map<number, InputFrame>>();
  private highestFrame = 0;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    ctx.blockConcurrencyWhile(async () => {
      this.migrate();
      const row = this.ctx.storage.sql
        .exec<{ highest_frame: number }>("SELECT highest_frame FROM room WHERE id = 1")
        .toArray()[0];
      this.highestFrame = row?.highest_frame ?? 0;
    });
  }

  private migrate(): void {
    this.ctx.storage.sql.exec(`
      CREATE TABLE IF NOT EXISTS _sql_schema_migrations (
        id INTEGER PRIMARY KEY,
        applied_at TEXT NOT NULL DEFAULT (datetime('now'))
      );
      CREATE TABLE IF NOT EXISTS room (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        room_code TEXT NOT NULL UNIQUE,
        created_at INTEGER NOT NULL,
        highest_frame INTEGER NOT NULL DEFAULT 0
      );
      CREATE TABLE IF NOT EXISTS players (
        player_id TEXT PRIMARY KEY,
        nickname TEXT NOT NULL COLLATE NOCASE UNIQUE,
        slot INTEGER NOT NULL UNIQUE,
        token TEXT NOT NULL UNIQUE,
        connected INTEGER NOT NULL DEFAULT 0,
        last_frame INTEGER NOT NULL DEFAULT 0,
        last_seen INTEGER NOT NULL
      );
      CREATE TABLE IF NOT EXISTS checkpoints (
        frame INTEGER NOT NULL,
        slot INTEGER NOT NULL,
        state_hash INTEGER NOT NULL,
        PRIMARY KEY (frame, slot)
      );
      INSERT OR IGNORE INTO _sql_schema_migrations (id) VALUES (1);
    `);
  }

  async create(roomCode: string, nickname: string): Promise<CreateResult> {
    const existing = this.ctx.storage.sql.exec("SELECT 1 FROM room WHERE id = 1").toArray();
    if (existing.length > 0) {
      return { created: false };
    }

    const session = this.newSession(roomCode, nickname, 0);
    const now = Date.now();
    this.ctx.storage.sql.exec(
      "INSERT INTO room (id, room_code, created_at) VALUES (1, ?, ?)",
      roomCode,
      now,
    );
    this.insertPlayer(session, now);
    return { created: true, session };
  }

  async join(roomCode: string, nickname: string): Promise<JoinResult> {
    const room = this.ctx.storage.sql
      .exec<{ room_code: string }>("SELECT room_code FROM room WHERE id = 1")
      .toArray()[0];
    if (room?.room_code !== roomCode) {
      return { joined: false, reason: "room_not_found" };
    }

    const duplicate = this.ctx.storage.sql
      .exec("SELECT 1 FROM players WHERE nickname = ? COLLATE NOCASE", nickname)
      .toArray();
    if (duplicate.length > 0) {
      return { joined: false, reason: "nickname_taken" };
    }

    const slots = new Set(
      this.ctx.storage.sql.exec<{ slot: number }>("SELECT slot FROM players").toArray().map((row) => row.slot),
    );
    let slot = 0;
    while (slots.has(slot) && slot < MAX_PLAYERS) slot += 1;
    if (slot >= MAX_PLAYERS) {
      return { joined: false, reason: "room_full" };
    }

    const session = this.newSession(roomCode, nickname, slot);
    this.insertPlayer(session, Date.now());
    return { joined: true, session };
  }

  private newSession(roomCode: string, nickname: string, slot: number): Session {
    return {
      roomCode,
      playerId: crypto.randomUUID(),
      token: crypto.randomUUID(),
      slot,
      nickname,
    };
  }

  private insertPlayer(session: Session, now: number): void {
    this.ctx.storage.sql.exec(
      `INSERT INTO players (player_id, nickname, slot, token, last_seen)
       VALUES (?, ?, ?, ?, ?)`,
      session.playerId,
      session.nickname,
      session.slot,
      session.token,
      now,
    );
  }

  override async fetch(request: Request): Promise<Response> {
    if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return Response.json({ error: "websocket_required" }, { status: 426 });
    }

    const token = request.headers.get("Authorization")?.replace(/^Bearer\s+/i, "");
    if (!token) {
      return Response.json({ error: "missing_token" }, { status: 401 });
    }

    const player = this.ctx.storage.sql
      .exec<PlayerRow>(
        `SELECT player_id, nickname, slot, token, connected, last_frame
         FROM players WHERE token = ?`,
        token,
      )
      .toArray()[0];
    if (!player) {
      return Response.json({ error: "invalid_token" }, { status: 401 });
    }

    for (const socket of this.ctx.getWebSockets()) {
      const state = socket.deserializeAttachment() as ConnectionState | null;
      if (state?.playerId === player.player_id) {
        socket.close(4001, "Replaced by resumed connection");
      }
    }

    const pair = new WebSocketPair();
    const client = pair[0];
    const server = pair[1];
    const state: ConnectionState = {
      playerId: player.player_id,
      nickname: player.nickname,
      slot: player.slot,
    };
    server.serializeAttachment(state);
    this.ctx.acceptWebSocket(server);
    this.ctx.storage.sql.exec(
      "UPDATE players SET connected = 1, last_seen = ? WHERE player_id = ?",
      Date.now(),
      player.player_id,
    );

    server.send(JSON.stringify({
      type: "welcome",
      protocol: PROTOCOL_VERSION,
      slot: player.slot,
      highestFrame: this.highestFrame,
      players: this.connectedPlayers(),
    }));
    this.broadcastJson({ type: "player_connected", slot: player.slot, nickname: player.nickname }, server);
    return new Response(null, { status: 101, webSocket: client });
  }

  override async webSocketMessage(socket: WebSocket, message: string | ArrayBuffer): Promise<void> {
    const state = socket.deserializeAttachment() as ConnectionState | null;
    if (!state) {
      socket.close(4002, "Missing session state");
      return;
    }

    if (typeof message === "string") {
      socket.send(JSON.stringify({ type: "error", code: "binary_required" }));
      return;
    }

    const header = new DataView(message);
    if (message.byteLength >= 2 && header.getUint8(0) === PROTOCOL_VERSION && header.getUint8(1) === ClientMessageType.Ping) {
      socket.send(encodePong(message));
      return;
    }

    if (message.byteLength >= 2 && header.getUint8(0) === PROTOCOL_VERSION && header.getUint8(1) === ClientMessageType.Relay) {
      const payload = parseRelayPacket(message);
      if (!payload) {
        socket.send(JSON.stringify({ type: "error", code: "invalid_relay_packet" }));
        return;
      }
      this.broadcastBinary(encodeServerRelay(state.slot, payload), socket);
      return;
    }

    const parsed = parseInputPacket(message);
    if (!parsed.ok) {
      socket.send(JSON.stringify({ type: "error", code: parsed.error }));
      return;
    }
    this.handleInput(state, parsed.value);
  }

  private handleInput(player: ConnectionState, input: InputFrame): void {
    const row = this.ctx.storage.sql
      .exec<{ last_frame: number }>("SELECT last_frame FROM players WHERE player_id = ?", player.playerId)
      .one();
    if (input.frame <= row.last_frame || input.frame > this.highestFrame + 600) {
      return;
    }

    this.highestFrame = Math.max(this.highestFrame, input.frame);
    this.ctx.storage.sql.exec(
      "UPDATE players SET last_frame = ?, last_seen = ? WHERE player_id = ?",
      input.frame,
      Date.now(),
      player.playerId,
    );
    if (input.frame % 60 === 0) {
      this.ctx.storage.sql.exec(
        "INSERT OR REPLACE INTO checkpoints (frame, slot, state_hash) VALUES (?, ?, ?)",
        input.frame,
        player.slot,
        input.stateHash,
      );
      this.detectDesync(input.frame);
    }
    if (input.frame % 120 === 0) {
      this.ctx.storage.sql.exec("UPDATE room SET highest_frame = ? WHERE id = 1", this.highestFrame);
      this.ctx.storage.sql.exec("DELETE FROM checkpoints WHERE frame < ?", input.frame - 600);
    }

    let bySlot = this.recentInputs.get(input.frame);
    if (!bySlot) {
      bySlot = new Map<number, InputFrame>();
      this.recentInputs.set(input.frame, bySlot);
    }
    bySlot.set(player.slot, input);
    for (const [frame] of this.recentInputs) {
      if (frame < this.highestFrame - 600) this.recentInputs.delete(frame);
    }
    this.broadcastBinary(encodeServerInput(player.slot, input));
  }

  private detectDesync(frame: number): void {
    const hashes = this.ctx.storage.sql
      .exec<{ slot: number; state_hash: number }>(
        `SELECT c.slot, c.state_hash FROM checkpoints c
         JOIN players p ON p.slot = c.slot
         WHERE c.frame = ? AND p.connected = 1`,
        frame,
      )
      .toArray();
    const connected = this.connectedPlayers().length;
    if (connected > 1 && hashes.length === connected && new Set(hashes.map((row) => row.state_hash)).size > 1) {
      this.broadcastJson({ type: "desync", frame, hashes });
    }
  }

  override async webSocketClose(socket: WebSocket, code: number, reason: string): Promise<void> {
    const state = socket.deserializeAttachment() as ConnectionState | null;
    if (state) {
      this.ctx.storage.sql.exec(
        "UPDATE players SET connected = 0, last_seen = ? WHERE player_id = ?",
        Date.now(),
        state.playerId,
      );
      this.broadcastJson({ type: "player_disconnected", slot: state.slot, nickname: state.nickname });
    }
    socket.close(code, reason);
  }

  override async webSocketError(socket: WebSocket): Promise<void> {
    const state = socket.deserializeAttachment() as ConnectionState | null;
    if (state) {
      this.ctx.storage.sql.exec(
        "UPDATE players SET connected = 0, last_seen = ? WHERE player_id = ?",
        Date.now(),
        state.playerId,
      );
    }
  }

  private connectedPlayers(): Array<{ slot: number; nickname: string }> {
    return this.ctx.storage.sql
      .exec<{ slot: number; nickname: string }>(
        "SELECT slot, nickname FROM players WHERE connected = 1 ORDER BY slot",
      )
      .toArray();
  }

  private broadcastJson(payload: object, except?: WebSocket): void {
    const message = JSON.stringify(payload);
    for (const socket of this.ctx.getWebSockets()) {
      if (socket !== except) socket.send(message);
    }
  }

  private broadcastBinary(payload: ArrayBuffer, except?: WebSocket): void {
    for (const socket of this.ctx.getWebSockets()) {
      if (socket !== except) socket.send(payload);
    }
  }
}
