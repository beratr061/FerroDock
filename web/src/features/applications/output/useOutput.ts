import { useEffect, useState } from "react";

import type { Schemas } from "@/shared/api/client";
import { waitForSignal } from "@/shared/realtime";

import { isActive } from "./status";

export interface Output {
  text: string;
  failed: boolean;
  finished: boolean;
}

export interface OutputSource {
  read: (offset: number) => Promise<Schemas["DeploymentLogDto"]>;
  waitForMore: (signal: AbortSignal) => Promise<void>;
}

const RETRY_MS = 3_600;
const MAX_KEPT_CHARS = 400_000;

async function follow(source: OutputSource, signal: AbortSignal, update: (next: (prev: Output) => Output) => void) {
  let offset = 0;
  while (!signal.aborted) {
    try {
      const chunk = await source.read(offset);
      if (signal.aborted) {
        return;
      }
      const drained = chunk.next_offset === offset;
      const finished = drained && !isActive(chunk.status);
      offset = chunk.next_offset;
      update((prev) => ({ text: (prev.text + chunk.text).slice(-MAX_KEPT_CHARS), failed: false, finished }));
      if (finished) {
        return;
      }
      if (drained) {
        await source.waitForMore(signal);
      }
    } catch {
      update((prev) => ({ ...prev, failed: true }));
      await waitForSignal(() => false, RETRY_MS, signal);
    }
  }
}

export function useOutput(id: string, sourceOf: (id: string) => OutputSource): Output {
  const [output, setOutput] = useState<Output>({ text: "", failed: false, finished: false });
  useEffect(() => {
    const controller = new AbortController();
    void follow(sourceOf(id), controller.signal, setOutput);
    return () => controller.abort();
  }, [id, sourceOf]);
  return output;
}
