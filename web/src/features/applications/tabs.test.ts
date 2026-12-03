import { describe, expect, it } from "vitest";

import { applicationTab, tabsOf } from "./tabs";

const image = { kind: "image" as const, image: "nginx" };

describe("application tabs", () => {
  it("offers previews only to applications built from Git", () => {
    expect(tabsOf({ source: image })).not.toContain("previews");
  });

  it("falls back to deployments when a preview has no such tab", () => {
    const tabs = tabsOf({ source: image, preview_of: "parent" });
    expect(applicationTab("settings", tabs)).toBe("deployments");
    expect(applicationTab("logs", tabs)).toBe("logs");
  });
});
