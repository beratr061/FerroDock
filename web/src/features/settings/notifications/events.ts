export const EVENT_GROUPS = [
  { key: "deployment", events: ["deployment.succeeded", "deployment.failed"] },
  { key: "backup", events: ["backup.succeeded", "backup.failed", "backup.missed"] },
  { key: "task", events: ["task.succeeded", "task.failed"] },
  { key: "server", events: ["container.crash_loop", "cpu.high", "memory.high", "disk.high", "server.unreachable", "cleanup.finished", "update.available"] },
] as const;

export const DEFAULT_EVENTS: string[] = [
  "deployment.failed",
  "backup.failed",
  "backup.missed",
  "task.failed",
  "container.crash_loop",
  "cpu.high",
  "memory.high",
  "disk.high",
  "server.unreachable",
];

export function eventLabel(event: string): string {
  return `notifications.events.${event.replace(".", "_")}`;
}
