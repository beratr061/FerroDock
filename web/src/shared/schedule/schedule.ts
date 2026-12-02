export const SCHEDULE_PRESETS = {
  quarterHourly: "*/15 * * * *",
  hourly: "0 * * * *",
  daily: "0 4 * * *",
  weekly: "0 4 * * 0",
} as const;

export const CUSTOM_SCHEDULE = "custom";

export interface ScheduleValues {
  preset: string;
  schedule: string;
  timezone: string;
}

export function presetOf(schedule: string): string {
  return Object.values<string>(SCHEDULE_PRESETS).includes(schedule) ? schedule : CUSTOM_SCHEDULE;
}

export function scheduleOf(values: ScheduleValues): string {
  return values.preset === CUSTOM_SCHEDULE ? values.schedule.trim() : values.preset;
}

export function browserTimezone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}
