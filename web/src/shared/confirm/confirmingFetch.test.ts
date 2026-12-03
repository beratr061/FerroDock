import { afterEach, describe, expect, it, vi } from "vitest";

import { confirmingFetch } from "./confirmingFetch";
import { answerPassword } from "./store";

function refusal(reason: string): Response {
  return Response.json({ error: { code: "FORBIDDEN", params: { reason } } }, { status: 403 });
}

function request(): Request {
  return new Request("http://panel.test/api/v1/members/1", { method: "PATCH", body: '{"role":"viewer"}' });
}

afterEach(() => vi.unstubAllGlobals());

describe("confirmingFetch", () => {
  it("repeats the same request after the password was confirmed", async () => {
    const bodies: string[] = [];
    const answers = [refusal("CONFIRMATION_REQUIRED"), new Response(null, { status: 204 })];
    vi.stubGlobal("fetch", async (sent: Request) => {
      bodies.push(await sent.text());
      return answers[bodies.length - 1];
    });
    const pending = confirmingFetch(request());
    await vi.waitFor(() => expect(bodies).toHaveLength(1));
    await new Promise((resolve) => setTimeout(resolve, 10));
    answerPassword(true);
    expect((await pending).status).toBe(204);
    expect(bodies).toEqual(['{"role":"viewer"}', '{"role":"viewer"}']);
  });

  it("passes other refusals through", async () => {
    const send = vi.fn(() => Promise.resolve(refusal("PASSWORD_INCORRECT")));
    vi.stubGlobal("fetch", send);
    expect((await confirmingFetch(request())).status).toBe(403);
    expect(send).toHaveBeenCalledTimes(1);
  });
});
