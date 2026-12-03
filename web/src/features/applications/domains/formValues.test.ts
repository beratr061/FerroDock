import { describe, expect, it } from "vitest";

import { EMPTY_DOMAIN_FORM, toForm, toRequest } from "./formValues";

describe("domain form", () => {
  it("round-trips a domain with options", () => {
    const domain = {
      id: "d1",
      host: "shop.example.com",
      path_prefix: "/api",
      container_port: 8080,
      https: true,
      service: null,
      basic_auth_user: "ops",
      maintenance: false,
    created_at: "2026-01-01T00:00:00Z",
      options: { strip_prefix: true, redirect_www: true, enabled: false, certificate: "external" as const },
    };
    const request = toRequest(toForm(domain), false);
    expect(request.path_prefix).toBe("/api");
    expect(request.options).toEqual(domain.options);
    expect(request.basic_auth).toBeNull();
  });

  it("drops options that do not apply", () => {
    const values = { ...EMPTY_DOMAIN_FORM, host: "a.example.com", https: false, externalCertificate: true, stripPrefix: true };
    const request = toRequest(values, false);
    expect(request.path_prefix).toBeNull();
    expect(request.options?.strip_prefix).toBe(false);
    expect(request.options?.certificate).toBe("letsencrypt");
  });
});
