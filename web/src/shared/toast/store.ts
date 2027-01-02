import { useSyncExternalStore } from "react";

export type ToastMessage =
  | "created"
  | "saved"
  | "deleted"
  | "copied"
  | "moved"
  | "deployQueued"
  | "backupQueued"
  | "backupStopping"
  | "restoreQueued"
  | "started"
  | "stopped"
  | "restarted";

export interface Toast {
  id: number;
  message: ToastMessage;
}

const VISIBLE_MS = 4_000;
const MAX_TOASTS = 3;

let toasts: Toast[] = [];
let lastId = 0;
const listeners = new Set<() => void>();

function publish(next: Toast[]): void {
  toasts = next;
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function currentToasts(): Toast[] {
  return toasts;
}

export function dismissToast(id: number): void {
  publish(toasts.filter((toast) => toast.id !== id));
}

export function showToast(message: ToastMessage): void {
  lastId += 1;
  const id = lastId;
  publish([...toasts, { id, message }].slice(-MAX_TOASTS));
  setTimeout(() => dismissToast(id), VISIBLE_MS);
}

export function useToasts(): Toast[] {
  return useSyncExternalStore(subscribe, currentToasts, currentToasts);
}
