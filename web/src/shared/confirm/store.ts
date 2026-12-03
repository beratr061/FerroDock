import { useSyncExternalStore } from "react";

type Answer = (confirmed: boolean) => void;

let waiting: Answer[] = [];
const listeners = new Set<() => void>();

function notify(): void {
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function askPassword(): Promise<boolean> {
  return new Promise((resolve) => {
    waiting = [...waiting, resolve];
    notify();
  });
}

export function answerPassword(confirmed: boolean): void {
  const answered = waiting;
  waiting = [];
  notify();
  answered.forEach((answer) => answer(confirmed));
}

export function useAskingPassword(): boolean {
  return useSyncExternalStore(subscribe, () => waiting.length > 0);
}
