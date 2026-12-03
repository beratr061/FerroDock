import { describe, expect, it } from "vitest";

import type { Server } from "@/shared/servers";

import { gigabytes, serverAddress } from "./presentation";

const server = (host: string): Server => ({ host, port: 22, username: "root" }) as Server;

describe("server presentation", () => {
  it("brackets IPv6 addresses", () => {
    expect(serverAddress(server("203.0.113.9"))).toBe("root@203.0.113.9:22");
    expect(serverAddress(server("2001:db8::1"))).toBe("root@[2001:db8::1]:22");
  });

  it("keeps a decimal only for small sizes", () => {
    expect(gigabytes(1_536)).toBe("1.5 GB");
    expect(gigabytes(51_200)).toBe("50 GB");
  });
});
