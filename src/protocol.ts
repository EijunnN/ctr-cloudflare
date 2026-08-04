export const PROTOCOL_VERSION = 1;
export const MAX_PLAYERS = 8;
export const INPUT_PACKET_BYTES = 16;
export const SERVER_INPUT_PACKET_BYTES = 20;
export const MAX_RELAY_PAYLOAD_BYTES = 2048;

export const enum ClientMessageType {
  Input = 1,
  Ping = 3,
  Relay = 5,
}

export const enum ServerMessageType {
  Input = 2,
  Pong = 4,
  Relay = 6,
}

export interface InputFrame {
  frame: number;
  buttons: number;
  leftX: number;
  leftY: number;
  rightX: number;
  rightY: number;
  stateHash: number;
}

export type ParseResult =
  | { ok: true; value: InputFrame }
  | { ok: false; error: string };

export function parseInputPacket(message: ArrayBuffer): ParseResult {
  if (message.byteLength !== INPUT_PACKET_BYTES) {
    return { ok: false, error: "invalid_packet_size" };
  }

  const view = new DataView(message);
  if (view.getUint8(0) !== PROTOCOL_VERSION) {
    return { ok: false, error: "unsupported_protocol" };
  }
  if (view.getUint8(1) !== ClientMessageType.Input) {
    return { ok: false, error: "unsupported_message" };
  }

  return {
    ok: true,
    value: {
      frame: view.getUint32(4, true),
      buttons: view.getUint16(8, true),
      leftX: view.getInt8(10),
      leftY: view.getInt8(11),
      rightX: view.getInt8(12),
      rightY: view.getInt8(13),
      stateHash: view.getUint16(14, true),
    },
  };
}

export function encodeServerInput(slot: number, input: InputFrame): ArrayBuffer {
  const packet = new ArrayBuffer(SERVER_INPUT_PACKET_BYTES);
  const view = new DataView(packet);
  view.setUint8(0, PROTOCOL_VERSION);
  view.setUint8(1, ServerMessageType.Input);
  view.setUint8(2, slot);
  view.setUint8(3, 0);
  view.setUint32(4, input.frame, true);
  view.setUint16(8, input.buttons, true);
  view.setInt8(10, input.leftX);
  view.setInt8(11, input.leftY);
  view.setInt8(12, input.rightX);
  view.setInt8(13, input.rightY);
  view.setUint16(14, input.stateHash, true);
  view.setUint32(16, Date.now() >>> 0, true);
  return packet;
}

export function encodePong(message: ArrayBuffer): ArrayBuffer {
  const packet = message.slice(0);
  const view = new DataView(packet);
  view.setUint8(0, PROTOCOL_VERSION);
  view.setUint8(1, ServerMessageType.Pong);
  return packet;
}

export function parseRelayPacket(message: ArrayBuffer): ArrayBuffer | null {
  if (message.byteLength < 3 || message.byteLength > MAX_RELAY_PAYLOAD_BYTES + 2) return null;
  const view = new DataView(message);
  if (view.getUint8(0) !== PROTOCOL_VERSION || view.getUint8(1) !== ClientMessageType.Relay) return null;
  return message.slice(2);
}

export function encodeServerRelay(slot: number, payload: ArrayBuffer): ArrayBuffer {
  const packet = new Uint8Array(payload.byteLength + 3);
  packet[0] = PROTOCOL_VERSION;
  packet[1] = ServerMessageType.Relay;
  packet[2] = slot;
  packet.set(new Uint8Array(payload), 3);
  return packet.buffer;
}
