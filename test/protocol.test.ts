import { describe, expect, it } from "vitest";
import {
  INPUT_PACKET_BYTES,
  encodeServerInput,
  encodeServerRelay,
  parseInputPacket,
  parseRelayPacket,
} from "../src/protocol";

describe("binary input protocol", () => {
  it("parses a valid controller frame and encodes the server slot", () => {
    const packet = new ArrayBuffer(INPUT_PACKET_BYTES);
    const view = new DataView(packet);
    view.setUint8(0, 1);
    view.setUint8(1, 1);
    view.setUint32(4, 42, true);
    view.setUint16(8, 0x1234, true);
    view.setInt8(10, -100);
    view.setInt8(11, 100);
    view.setUint16(14, 0xbeef, true);

    const result = parseInputPacket(packet);
    expect(result).toEqual({
      ok: true,
      value: {
        frame: 42,
        buttons: 0x1234,
        leftX: -100,
        leftY: 100,
        rightX: 0,
        rightY: 0,
        stateHash: 0xbeef,
      },
    });
    if (!result.ok) throw new Error("packet should parse");
    expect(new DataView(encodeServerInput(3, result.value)).getUint8(2)).toBe(3);
  });

  it("rejects malformed packets", () => {
    expect(parseInputPacket(new ArrayBuffer(3))).toEqual({ ok: false, error: "invalid_packet_size" });
  });

  it("wraps raw ENet datagrams without changing their bytes", () => {
    const clientPacket = Uint8Array.from([1, 5, 0xde, 0xad, 0xbe, 0xef]).buffer;
    const payload = parseRelayPacket(clientPacket);
    expect(payload).not.toBeNull();
    expect(Array.from(new Uint8Array(payload!))).toEqual([0xde, 0xad, 0xbe, 0xef]);
    expect(Array.from(new Uint8Array(encodeServerRelay(1, payload!)))).toEqual([
      1, 6, 1, 0xde, 0xad, 0xbe, 0xef,
    ]);
  });
});
