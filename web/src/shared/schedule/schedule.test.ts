import { describe, expect, it } from "vitest";

import { CUSTOM_SCHEDULE, presetOf, scheduleOf } from "./schedule";

describe("schedule", () => {
  it("recognises presets and keeps anything else as custom", () => {
    expect(presetOf("0 4 * * *")).toBe("0 4 * * *");
    expect(presetOf("5 1 * * 1")).toBe(CUSTOM_SCHEDULE);
  });

  it("uses the typed expression only for custom schedules", () => {
    expect(scheduleOf({ preset: "0 * * * *", schedule: "5 1 * * 1", timezone: "UTC" })).toBe("0 * * * *");
    expect(scheduleOf({ preset: CUSTOM_SCHEDULE, schedule: " 5 1 * * 1 ", timezone: "UTC" })).toBe("5 1 * * 1");
  });
});
