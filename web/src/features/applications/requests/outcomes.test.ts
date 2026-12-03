import { describe, expect, it } from "vitest";

import { shares, statusTone } from "./outcomes";

describe("request outcomes", () => {
  it("lays the shares end to end", () => {
    const parts = shares({ successful: 6, redirected: 0, refused: 3, failed: 1 });
    expect(parts.map(({ start, percent }) => [start, percent])).toEqual([
      [0, 60],
      [60, 0],
      [60, 30],
      [90, 10],
    ]);
  });

  it("stays empty without requests", () => {
    expect(shares({ successful: 0, redirected: 0, refused: 0, failed: 0 }).every(({ percent }) => percent === 0)).toBe(true);
  });

  it("colours a status by its class", () => {
    expect([204, 301, 404, 502, 101].map(statusTone)).toEqual(["success", "info", "warning", "danger", "neutral"]);
  });
});
