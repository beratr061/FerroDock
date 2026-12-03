import { ApiError } from "./client";

const OWNER_GONE = new Set(["APPLICATION_NOT_FOUND", "DATABASE_NOT_FOUND", "PROJECT_NOT_FOUND", "SERVER_NOT_FOUND"]);

export function pollUnlessGone(error: unknown, interval: number | false): number | false {
  return error instanceof ApiError && OWNER_GONE.has(error.code) ? false : interval;
}
