import { describe, expect, it } from "vitest";

import type { ScheduledTask } from "./api";
import { toForm, toRequest, validTimeout } from "./formValues";

const task: ScheduledTask = {
  id: "t",
  application_id: "a",
  name: "Clean sessions",
  command: "php artisan session:clean",
  service: "web",
  schedule: "5 1 * * 1",
  timezone: "Europe/Istanbul",
  timeout_seconds: 90,
  enabled: false,
  next_run_at: "2026-12-03T00:00:00Z",
};

describe("task form", () => {
  it("round-trips a task", () => {
    expect(toRequest(toForm(task))).toEqual({
      name: "Clean sessions",
      command: "php artisan session:clean",
      service: "web",
      schedule: "5 1 * * 1",
      timezone: "Europe/Istanbul",
      timeout_seconds: 90,
      enabled: false,
    });
  });

  it("sends no service for a single container", () => {
    expect(toRequest({ ...toForm(task), service: " " }).service).toBeNull();
  });

  it("bounds the time limit", () => {
    expect(validTimeout("0.5")).toBe(true);
    expect(validTimeout("1440")).toBe(true);
    expect(validTimeout("1441")).toBe(false);
    expect(validTimeout("0")).toBe(false);
    expect(validTimeout("x")).toBe(false);
    expect(validTimeout("")).toBe(false);
  });
});
