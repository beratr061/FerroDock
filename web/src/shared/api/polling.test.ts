import { environmentManager, QueryClient, QueryObserver } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ApiError } from "./client";
import { pollUnlessGone } from "./polling";

const INTERVAL_MS = 1_000;

async function requestsAfterFailure(error: ApiError): Promise<number> {
  const queryFn = vi.fn<() => Promise<string>>().mockResolvedValueOnce("running").mockRejectedValue(error);
  const observer = new QueryObserver(new QueryClient(), {
    queryKey: ["usage"],
    queryFn,
    refetchInterval: (query) => pollUnlessGone(query.state.error, INTERVAL_MS),
    refetchIntervalInBackground: true,
    retry: false,
  });
  const unsubscribe = observer.subscribe(() => undefined);
  await vi.advanceTimersByTimeAsync(INTERVAL_MS * 10.5);
  unsubscribe();
  return queryFn.mock.calls.length;
}

describe("polling", () => {
  beforeEach(() => {
    environmentManager.setIsServer(() => false);
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("stops once the owner is deleted", async () => {
    expect(await requestsAfterFailure(new ApiError("DATABASE_NOT_FOUND", 404))).toBe(2);
  });

  it.each([
    ["CONTAINER_NOT_FOUND", 404],
    ["NETWORK", 404],
    ["NETWORK", 502],
  ])("keeps going after a passing %s failure with status %i", async (code, status) => {
    expect(await requestsAfterFailure(new ApiError(code, status))).toBeGreaterThan(5);
  });
});
