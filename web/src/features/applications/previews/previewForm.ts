import type { PreviewSettings } from "./api";

export interface PreviewForm {
  enabled: boolean;
  hostPattern: string;
  port: string;
  service: string;
  https: boolean;
  limit: string;
  label: string;
}

export const MAX_PREVIEWS = 50;
export const MAX_PORT = 65_535;

export function toForm(settings: PreviewSettings): PreviewForm {
  return {
    enabled: settings.enabled,
    hostPattern: settings.host_pattern ?? "",
    port: String(settings.container_port),
    service: settings.service ?? "",
    https: settings.https,
    limit: String(settings.max_previews),
    label: settings.required_label ?? "",
  };
}

const optional = (text: string): string | null => text.trim() || null;

export function toRequest(form: PreviewForm): PreviewSettings {
  return {
    enabled: form.enabled,
    host_pattern: optional(form.hostPattern),
    container_port: Number(form.port),
    service: optional(form.service),
    https: form.https,
    max_previews: Number(form.limit),
    required_label: optional(form.label),
  };
}

function within(value: string, max: number): boolean {
  return /^\s*\d+\s*$/.test(value) && Number(value) >= 1 && Number(value) <= max;
}

export const validPort = (value: string): boolean => within(value, MAX_PORT);
export const validLimit = (value: string): boolean => within(value, MAX_PREVIEWS);
export const validPattern = (value: string): boolean => value.trim() === "" || value.includes("{{pr}}");
