import { describe, expect, it } from "vitest";

import type { Channel, ChannelSettings } from "./api";
import { toForm, toRequest } from "./channelForm";

function channel(settings: ChannelSettings): Channel {
  return {
    id: "c",
    name: "Ops",
    settings,
    has_secret: true,
    events: ["backup.failed"],
    language: "tr",
    enabled: true,
    created_at: "2026-12-03T00:00:00Z",
  };
}

describe("notification channel form", () => {
  it("round-trips every kind of settings", () => {
    const all: ChannelSettings[] = [
      { kind: "slack" },
      { kind: "discord" },
      { kind: "telegram", chat_id: "-100", thread_id: 7 },
      { kind: "ntfy", server: "https://ntfy.sh", topic: "ops" },
      { kind: "gotify", server: "https://push.example.com" },
      { kind: "webhook", url: "https://example.com/hook" },
      {
        kind: "email",
        host: "smtp.example.com",
        port: 465,
        security: "tls",
        username: null,
        from: "panel@example.com",
        to: ["a@example.com", "b@example.com"],
      },
    ];
    for (const settings of all) {
      expect(toRequest(toForm(channel(settings), "en")).settings).toEqual(settings);
    }
  });

  it("keeps the stored secret unless one is typed or cleared", () => {
    const form = toForm(channel({ kind: "slack" }), "en");
    expect(toRequest(form).secret).toBeNull();
    expect(toRequest({ ...form, secret: " x " }).secret).toBe("x");
    expect(toRequest({ ...form, clearSecret: true }).secret).toBe("");
  });

  it("starts in the language of the panel with failures only", () => {
    const form = toForm(null, "tr");
    expect(form.language).toBe("tr");
    expect(form.events).toContain("deployment.failed");
    expect(form.events).not.toContain("deployment.succeeded");
  });
});
