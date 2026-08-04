import { exports } from "cloudflare:workers";
import { describe, expect, it } from "vitest";

describe("room API", () => {
  it("creates a room and joins it with a second nickname", async () => {
    const created = await exports.default.fetch("https://example.test/v1/rooms", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ nickname: "Crash" }),
    });
    expect(created.status).toBe(201);
    const host = await created.json<{ roomCode: string; token: string; slot: number }>();
    expect(host.roomCode).toMatch(/^[A-HJ-NP-Z2-9]{8}$/);
    expect(host.token).toBeTruthy();
    expect(host.slot).toBe(0);

    const joined = await exports.default.fetch(`https://example.test/v1/rooms/${host.roomCode}/join`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ nickname: "Coco" }),
    });
    expect(joined.status).toBe(201);
    const guest = await joined.json<{ slot: number }>();
    expect(guest.slot).toBe(1);
  });

  it("rejects invalid and duplicate nicknames", async () => {
    const invalid = await exports.default.fetch("https://example.test/v1/rooms", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ nickname: "!" }),
    });
    expect(invalid.status).toBe(400);

    const created = await exports.default.fetch("https://example.test/v1/rooms", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ nickname: "Polar" }),
    });
    const host = await created.json<{ roomCode: string }>();
    const duplicate = await exports.default.fetch(`https://example.test/v1/rooms/${host.roomCode}/join`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ nickname: "polar" }),
    });
    expect(duplicate.status).toBe(422);
  });
});
