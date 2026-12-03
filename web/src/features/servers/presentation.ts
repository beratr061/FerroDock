import type { Server } from "@/shared/servers";
import type { StatusTone } from "@/shared/ui";

export const STATUS_TONES: Record<Server["status"], StatusTone> = {
  new: "warning",
  preparing: "info",
  ready: "success",
  failed: "danger",
};

export function serverAddress(server: Server): string {
  const host = server.host.includes(":") ? `[${server.host}]` : server.host;
  return `${server.username}@${host}:${server.port}`;
}

export function gigabytes(megabytes: number): string {
  return `${(megabytes / 1024).toFixed(megabytes < 10_240 ? 1 : 0)} GB`;
}
