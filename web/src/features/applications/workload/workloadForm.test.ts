import { describe, expect, it } from "vitest";

import { healthRange, inRange, toForm, toRequest } from "./workloadForm";

describe("workload form", () => {
  it("round-trips limits and an HTTP health check", () => {
    const settings = {
      memory_limit_mb: 512,
      cpu_limit_millis: 1500,
      stop_grace_seconds: 30,
      health: {
        kind: "http" as const,
        target: "/health",
        port: 8080,
        interval_seconds: 10,
        timeout_seconds: 5,
        retries: 3,
        start_period_seconds: 20,
      },
      options: {
        run_init: false,
        gpus: true,
        shm_size_mb: 128,
        nofile_limit: 4096,
        extra_hosts: ["db:10.0.0.5", "b:::1"],
        cap_add: ["NET_ADMIN"],
        cap_drop: ["ALL"],
      },
    };
    expect(toRequest(toForm(settings))).toEqual(settings);
  });

  it("drops the health check and empty limits", () => {
    const form = { ...toForm({ stop_grace_seconds: 15 }), mode: "none" as const };
    expect(toRequest(form)).toMatchObject({
      memory_limit_mb: null,
      cpu_limit_millis: null,
      stop_grace_seconds: 15,
      health: null,
    });
  });

  it("checks ranges", () => {
    expect(inRange("", healthRange.port, true)).toBe(true);
    expect(inRange("", healthRange.port)).toBe(false);
    expect(inRange("0", healthRange.retries)).toBe(false);
    expect(inRange("12a", healthRange.interval)).toBe(false);
  });
});
