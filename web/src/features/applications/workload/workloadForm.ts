import type { HealthKind, WorkloadSettings } from "./api";
import { optionsToForm, optionsToRequest, type OptionsForm } from "./optionsForm";

export type HealthMode = "none" | HealthKind;

export interface WorkloadForm extends OptionsForm {
  memory: string;
  cpus: string;
  stopGrace: string;
  mode: HealthMode;
  target: string;
  port: string;
  interval: string;
  timeout: string;
  retries: string;
  startPeriod: string;
}

const MILLIS_PER_CPU = 1000;

export const limitsRange = { memory: [64, 1_048_576], cpus: [0.05, 256], stopGrace: [1, 600] } as const;
export const healthRange = {
  interval: [1, 3600],
  timeout: [1, 600],
  retries: [1, 100],
  startPeriod: [0, 3600],
  port: [1, 65535],
} as const;

export function inRange(value: string, [min, max]: readonly [number, number], optional = false): boolean {
  if (value.trim() === "") {
    return optional;
  }
  const number = Number(value);
  return Number.isFinite(number) && number >= min && number <= max;
}

const text = (value: number | null | undefined, fallback = ""): string => (value == null ? fallback : String(value));

export function toForm(settings: WorkloadSettings): WorkloadForm {
  const health = settings.health ?? null;
  return {
    ...optionsToForm(settings.options),
    memory: text(settings.memory_limit_mb),
    cpus: settings.cpu_limit_millis == null ? "" : String(settings.cpu_limit_millis / MILLIS_PER_CPU),
    stopGrace: String(settings.stop_grace_seconds),
    mode: health?.kind ?? "none",
    target: health?.target ?? "/",
    port: text(health?.port),
    interval: text(health?.interval_seconds, "10"),
    timeout: text(health?.timeout_seconds, "5"),
    retries: text(health?.retries, "3"),
    startPeriod: text(health?.start_period_seconds, "30"),
  };
}

const optionalNumber = (value: string): number | null => (value.trim() === "" ? null : Number(value));

function toHealth(form: WorkloadForm): NonNullable<WorkloadSettings["health"]> | null {
  if (form.mode === "none") {
    return null;
  }
  return {
    kind: form.mode,
    target: form.target.trim(),
    port: form.mode === "http" ? optionalNumber(form.port) : null,
    interval_seconds: Number(form.interval),
    timeout_seconds: Number(form.timeout),
    retries: Number(form.retries),
    start_period_seconds: Number(form.startPeriod),
  };
}

export function toRequest(form: WorkloadForm): WorkloadSettings {
  const cpus = optionalNumber(form.cpus);
  const memory = optionalNumber(form.memory);
  return {
    memory_limit_mb: memory == null ? null : Math.round(memory),
    cpu_limit_millis: cpus == null ? null : Math.round(cpus * MILLIS_PER_CPU),
    stop_grace_seconds: Number(form.stopGrace),
    health: toHealth(form),
    options: optionsToRequest(form),
  };
}
