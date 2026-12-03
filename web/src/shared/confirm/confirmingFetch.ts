import { askPassword } from "./store";

async function wantsPassword(response: Response): Promise<boolean> {
  if (response.status !== 403) {
    return false;
  }
  const body: unknown = await response.clone().json().catch(() => null);
  return JSON.stringify(body).includes('"CONFIRMATION_REQUIRED"');
}

export async function confirmingFetch(request: Request): Promise<Response> {
  const again = request.clone();
  const response = await fetch(request);
  if ((await wantsPassword(response)) && (await askPassword())) {
    return fetch(again);
  }
  return response;
}
