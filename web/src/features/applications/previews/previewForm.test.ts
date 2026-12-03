import { describe, expect, it } from "vitest";

import { toForm, toRequest, validLimit, validPattern, validPort } from "./previewForm";

describe("preview settings form", () => {
  it("round-trips settings", () => {
    const settings = {
      enabled: true,
      host_pattern: "pr-{{pr}}.{{app}}.example.com",
      container_port: 8080,
      service: "web",
      https: true,
      max_previews: 3,
      required_label: "preview",
    };
    expect(toRequest(toForm(settings))).toEqual(settings);
  });

  it("sends empty fields as missing", () => {
    const form = { enabled: false, hostPattern: " ", port: "3000", service: "", https: false, limit: "5", label: "" };
    expect(toRequest(form)).toMatchObject({ host_pattern: null, service: null, required_label: null });
  });

  it("checks ranges and the pull request number in the pattern", () => {
    expect(validPort("65536")).toBe(false);
    expect(validPort("80")).toBe(true);
    expect(validLimit("0")).toBe(false);
    expect(validLimit("")).toBe(false);
    expect(validPattern("preview.example.com")).toBe(false);
    expect(validPattern("{{pr}}.example.com")).toBe(true);
    expect(validPattern("")).toBe(true);
  });
});
