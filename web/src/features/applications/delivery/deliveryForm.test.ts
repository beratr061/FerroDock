import { describe, expect, it } from "vitest";

import { toForm, toRequest, validDrain, validKeptImages } from "./deliveryForm";

describe("deploy rules form", () => {
  it("round-trips rules", () => {
    const settings = {
      trigger: "tag" as const,
      tag_pattern: "v*",
      watch_paths: ["apps/web/**", "!docs"],
      pre_deploy_command: "npm run migrate",
      post_deploy_command: null,
      drain_seconds: 5,
      kept_images: 8,
    };
    expect(toRequest(toForm(settings))).toEqual(settings);
  });

  it("drops blank lines and empty commands", () => {
    const request = toRequest({
      trigger: "push",
      tagPattern: "v*",
      watchPaths: " src \n\n",
      preDeploy: "  ",
      postDeploy: "",
      drain: "0",
      keptImages: "5",
    });
    expect(request).toEqual({
      trigger: "push",
      tag_pattern: null,
      watch_paths: ["src"],
      pre_deploy_command: null,
      post_deploy_command: null,
      drain_seconds: 0,
      kept_images: 5,
    });
    expect(validDrain("301")).toBe(false);
    expect(validDrain("")).toBe(false);
    expect(validKeptImages("0")).toBe(false);
    expect(validKeptImages("50")).toBe(true);
    expect(validKeptImages("51")).toBe(false);
  });
});
