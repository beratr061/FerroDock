import type { MonitoringSettings } from "./api";

export const MIN_PERCENT = 50;
export const MAX_PERCENT = 99;

export interface LimitsForm {
  enabled: boolean;
  cpu: string;
  memory: string;
  disk: string;
}

function toText(value: number | null | undefined): string {
  return value == null ? "" : String(value);
}

function toPercent(value: string): number | null {
  return value.trim() === "" ? null : Number(value);
}

export function toForm(settings: MonitoringSettings): LimitsForm {
  return {
    enabled: settings.enabled,
    cpu: toText(settings.cpu_percent),
    memory: toText(settings.memory_percent),
    disk: toText(settings.disk_percent),
  };
}

export function toRequest(form: LimitsForm): MonitoringSettings {
  return {
    enabled: form.enabled,
    cpu_percent: toPercent(form.cpu),
    memory_percent: toPercent(form.memory),
    disk_percent: toPercent(form.disk),
  };
}

export function validLimit(value: string): boolean {
  const text = value.trim();
  return text === "" || (/^\d{2}$/.test(text) && Number(text) >= MIN_PERCENT && Number(text) <= MAX_PERCENT);
}
