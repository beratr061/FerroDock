import { describe, expect, it } from "vitest";

import { relativeTime } from "./relativeTime";

const NOW = Date.parse("2027-01-02T12:00:00Z");

describe("relative time", () => {
  it("uses the largest unit that fits", () => {
    expect(relativeTime("2027-01-02T11:59:40Z", "en", NOW)).toBe("now");
    expect(relativeTime("2027-01-02T11:55:00Z", "en", NOW)).toBe("5 minutes ago");
    expect(relativeTime("2027-01-01T11:00:00Z", "en", NOW)).toBe("yesterday");
    expect(relativeTime("2026-11-20T12:00:00Z", "tr", NOW)).toBe("geçen ay");
  });
});
