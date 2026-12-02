import { describe, expect, it } from "vitest";

import { toForm, toRequest, validDrain } from "./deliveryForm";

describe("deploy rules form", () => {
  it("round-trips rules", () => {
    const settings = {
      watch_paths: ["apps/web/**", "!docs"],
      pre_deploy_command: "npm run migrate",
      post_deploy_command: null,
      drain_seconds: 5,
    };
    expect(toRequest(toForm(settings))).toEqual(settings);
  });

  it("drops blank lines and empty commands", () => {
    const request = toRequest({ watchPaths: " src \n\n", preDeploy: "  ", postDeploy: "", drain: "0" });
    expect(request).toEqual({ watch_paths: ["src"], pre_deploy_command: null, post_deploy_command: null, drain_seconds: 0 });
    expect(validDrain("301")).toBe(false);
    expect(validDrain("")).toBe(false);
  });
});
