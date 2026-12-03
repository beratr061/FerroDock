import { describe, expect, it } from "vitest";

import { repositoryPath, repositoryUrl } from "./repositoryUrl";

describe("repository addresses", () => {
  it("round-trips nested paths and hosts under a sub path", () => {
    const url = repositoryUrl("https://git.example.com/forge/", "team/sub/web");
    expect(url).toBe("https://git.example.com/forge/team/sub/web.git");
    expect(repositoryPath("https://git.example.com/forge", url)).toBe("team/sub/web");
  });

  it("finds no path on another host", () => {
    expect(repositoryPath("https://github.com", "https://github.com.example.net/a/b.git")).toBe("");
  });
});
