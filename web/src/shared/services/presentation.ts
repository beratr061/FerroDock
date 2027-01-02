import type { StatusTone } from "@/shared/ui";

import type { Service, ServiceState } from "./api";

export const STATE_TONES: Record<ServiceState, StatusTone> = {
  running: "success",
  deploying: "info",
  unhealthy: "warning",
  stopped: "neutral",
  failed: "danger",
  not_deployed: "neutral",
  unknown: "warning",
};

const ENGINE_LABELS: Record<string, string> = {
  postgres: "PostgreSQL",
  mysql: "MySQL",
  mariadb: "MariaDB",
  mongo: "MongoDB",
  redis: "Redis",
  valkey: "Valkey",
};

const TROUBLED: readonly ServiceState[] = ["failed", "unhealthy", "unknown"];

export interface StateCounts {
  running: number;
  deploying: number;
  attention: number;
  idle: number;
}

export function engineLabel(engine: string): string {
  return ENGINE_LABELS[engine] ?? engine;
}

export function serviceDetail(service: Service): string {
  return service.kind === "database" ? `${engineLabel(service.source)} ${service.detail}` : service.detail;
}

export function needsAttention(service: Service): boolean {
  return TROUBLED.includes(service.state) || (service.last_deployment_failed && service.state !== "deploying");
}

export function countStates(services: Service[]): StateCounts {
  const counts: StateCounts = { running: 0, deploying: 0, attention: 0, idle: 0 };
  for (const service of services) {
    if (service.state === "running") {
      counts.running += 1;
    } else if (service.state === "deploying") {
      counts.deploying += 1;
    } else if (service.state === "stopped" || service.state === "not_deployed") {
      counts.idle += 1;
    }
    if (needsAttention(service)) {
      counts.attention += 1;
    }
  }
  return counts;
}

export function matchesService(service: Service, query: string): boolean {
  const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
  const haystack = [service.name, serviceDetail(service), service.address ?? "", ...service.tags].join(" ").toLocaleLowerCase();
  return words.every((word) => haystack.includes(word));
}
