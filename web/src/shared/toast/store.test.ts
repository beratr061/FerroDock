import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { currentToasts, showToast } from "./store";

describe("toasts", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("keep the newest three and leave on their own", () => {
    for (const message of ["created", "saved", "deleted", "started"] as const) {
      showToast(message);
    }
    expect(currentToasts().map((toast) => toast.message)).toEqual(["saved", "deleted", "started"]);
    vi.runAllTimers();
    expect(currentToasts()).toEqual([]);
  });
});
