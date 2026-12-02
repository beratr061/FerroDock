import { describe, expect, it } from "vitest";

import { formatBytes } from "./formatBytes";

describe("formatBytes", () => {
  it("picks the largest unit that keeps the number readable", () => {
    expect(formatBytes(0, "en")).toBe("0 byte");
    expect(formatBytes(1536, "en")).toBe("1.5 kB");
    expect(formatBytes(3 * 1024 ** 3, "en")).toBe("3 GB");
    expect(formatBytes(5000 * 1024 ** 4, "en")).toBe("5,000 TB");
  });
});
