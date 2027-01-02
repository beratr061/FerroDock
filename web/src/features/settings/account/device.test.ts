import { describe, expect, it } from "vitest";

import { readDevice } from "./device";

describe("device names", () => {
  it("tells browsers that imitate each other apart", () => {
    const edge = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/140.0 Safari/537.36 Edg/140.0";
    const phone = "Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) AppleWebKit/605.1 Version/19.0 Mobile Safari/604.1";
    const android = "Mozilla/5.0 (Linux; Android 16; Pixel 9) AppleWebKit/537.36 Chrome/140.0 Mobile Safari/537.36";
    expect(readDevice(edge)).toEqual({ browser: "Edge", system: "Windows" });
    expect(readDevice(phone)).toEqual({ browser: "Safari", system: "iOS" });
    expect(readDevice(android)).toEqual({ browser: "Chrome", system: "Android" });
  });

  it("does not guess at unknown clients", () => {
    expect(readDevice("curl/8.15.0")).toBeUndefined();
    expect(readDevice(null)).toBeUndefined();
  });
});
