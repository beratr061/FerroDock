import { describe, expect, it } from "vitest";

import { search, type PaletteItem } from "./matching";

const database: PaletteItem = { id: "1", kind: "database", label: "Sipariş DB", detail: "Mağaza / production", to: "/databases/1" };
const page: PaletteItem = { id: "2", kind: "page", label: "API keys", detail: "/settings/api-keys", to: "/settings/api-keys" };
const service: PaletteItem = { id: "3", kind: "application", label: "api", detail: "Mağaza / production", to: "/applications/3" };

describe("palette search", () => {
  it("matches every word, ignoring case and accents", () => {
    expect(search([database], "")).toEqual([database]);
    expect(search([database], "siparis")).toEqual([database]);
    expect(search([database], "magaza DB")).toEqual([database]);
    expect(search([database], "siparis redis")).toEqual([]);
  });

  it("puts an exact name before a page that only starts with it", () => {
    expect(search([page, service], "api")).toEqual([service, page]);
  });
});
