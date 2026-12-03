import { describe, expect, it } from "vitest";

import type { Application } from "./api";
import { defaultPort, EMPTY_SOURCE, isCompose, sourceValues, toSourceRequest } from "./sourceForm";

const application: Application = {
  id: "a",
  environment_id: "e",
  project_id: "p",
  name: "web",
  slug: "web",
  description: "",
  strategy: "recreate",
  compose_trusted: false,
  request_log: false,
  tags: [],
  created_at: "",
  updated_at: "",
  source: {
    kind: "git",
    connection_id: "c",
    url: "https://example.com/a.git",
    branch: "main",
    build_kind: "dockerfile",
    build_path: "Dockerfile",
    build_context: "apps/web",
    options: { target: "production", submodules: true, spa: false, isolated: false },
  },
};

describe("source form", () => {
  it("keeps the root directory and build options when nothing is edited", () => {
    expect(toSourceRequest(sourceValues(application))).toEqual(application.source);
  });

  it("leaves empty fields to the server defaults", () => {
    const request = toSourceRequest({ ...EMPTY_SOURCE, url: "https://example.com/a.git", buildKind: "railpack" });
    expect(request).toMatchObject({ connection_id: null, build_path: null, build_context: null, options: { target: null } });
  });

  it("sends a stored compose file back as it was loaded", () => {
    const stored: Application = { ...application, source: { kind: "compose", isolated: true } };
    const request = toSourceRequest(sourceValues(stored, "services: {}"));
    expect(request).toEqual({ kind: "compose", content: "services: {}", isolated: true });
    expect(isCompose(stored)).toBe(true);
  });

  it("suggests the port builders assign", () => {
    expect(defaultPort(application)).toBe("80");
    const source = { ...application.source, build_kind: "railpack" } as Application["source"];
    expect(defaultPort({ ...application, source })).toBe("3000");
  });
});
