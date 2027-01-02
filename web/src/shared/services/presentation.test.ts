import { describe, expect, it } from "vitest";

import type { Service } from "./api";
import { countStates, matchesService, needsAttention, serviceDetail } from "./presentation";

function service(overrides: Partial<Service>): Service {
  return {
    id: "1",
    kind: "application",
    project_id: "p",
    environment_id: "e",
    name: "web",
    source: "image",
    detail: "nginx:1.29",
    tags: [],
    state: "running",
    last_deployment_failed: false,
    ...overrides,
  };
}

describe("service presentation", () => {
  it("names the database engine with its version", () => {
    expect(serviceDetail(service({ kind: "database", source: "postgres", detail: "18" }))).toBe("PostgreSQL 18");
  });

  it("flags a running service whose last deployment failed until a new one starts", () => {
    expect(needsAttention(service({ last_deployment_failed: true }))).toBe(true);
    expect(needsAttention(service({ last_deployment_failed: true, state: "deploying" }))).toBe(false);
    expect(needsAttention(service({ state: "stopped" }))).toBe(false);
  });

  it("counts a service that runs but needs attention in both groups", () => {
    const counts = countStates([service({ last_deployment_failed: true }), service({ state: "stopped" }), service({ state: "failed" })]);
    expect(counts).toEqual({ running: 1, deploying: 0, attention: 2, idle: 1 });
  });

  it("searches names, sources, addresses and tags", () => {
    const shop = service({ address: "https://shop.example.com", tags: ["edge"] });
    expect(matchesService(shop, "WEB shop")).toBe(true);
    expect(matchesService(shop, "edge nginx")).toBe(true);
    expect(matchesService(shop, "redis")).toBe(false);
  });
});
