import { describe, expect, it } from "vitest";

import { toForm, toRequest, validLimit } from "./limitsForm";

describe("usage limits form", () => {
  it("round-trips settings and treats an empty field as no limit", () => {
    const settings = { enabled: true, cpu_percent: 90, memory_percent: null, disk_percent: 85 };
    expect(toForm(settings).memory).toBe("");
    expect(toRequest(toForm(settings))).toEqual(settings);
  });

  it("accepts percentages from 50 to 99", () => {
    expect(["", "50", " 99 "].every(validLimit)).toBe(true);
    expect(["49", "100", "9a", "-5"].some(validLimit)).toBe(false);
  });
});
