import { describe, expect, it } from "vitest";

import type { Template, TemplateDetail } from "./api";
import { categoriesOf, visibleTemplates } from "./filter";
import { installValues, toInstallRequest } from "./request";

function template(id: string, category: string, tags: string[]): Template {
  return { id, name: id, slogan: "", category, tags };
}

const ALL = [template("Ghost", "cms", ["blog"]), template("Gitea", "git,code", ["code"]), template("Plain", "", [])];

describe("template catalogue", () => {
  it("searches names and tags inside a category", () => {
    expect(categoriesOf(ALL)).toEqual(["cms", "code", "git"]);
    expect(visibleTemplates(ALL, "BLOG", "").map(({ id }) => id)).toEqual(["Ghost"]);
    expect(visibleTemplates(ALL, "g", "git").map(({ id }) => id)).toEqual(["Gitea"]);
  });

  it("leaves empty settings and hosts to the server", () => {
    const detail: TemplateDetail = {
      template: template("ghost", "cms", []),
      compose: "",
      wants_host_access: false,
      addresses: [{ service: "ghost", port: 2368, path: "" }],
      settings: [{ key: "THEME", default: "casper", required: false }, { key: "TOKEN", required: true }],
    };
    const values = installValues(detail);
    values.settings = [{ key: "THEME", value: "" }, { key: "TOKEN", value: "abc" }];
    expect(toInstallRequest("ghost", values)).toEqual({
      template_id: "ghost",
      name: "ghost",
      server_id: null,
      addresses: [{ service: "ghost", port: 2368, path: null, host: null, https: true }],
      settings: [{ key: "TOKEN", value: "abc" }],
    });
  });
});
